//! The loop thread: executes the [`Action`]s [`crate::state::step`]
//! returns. All I/O lives here — opening the dongle, reading key and
//! audio events, rendering a frame, planning packets and sending
//! them — and `step` only ever sees the outcomes as [`Event`]s.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;
use std::time::Instant;

use aula_audio::AudioSource;
use aula_fx::Engine as FxEngine;
use aula_fx::Event as FxEvent;
use aula_fx::KeyPos;
use aula_hid::Connection;
use aula_hid::Transport;
use aula_input::InputSource;
use aula_proto::F75_ANSI;
use aula_proto::Frame;
use aula_proto::PlanKind;
use aula_proto::Planner;
use aula_proto::Rgb;
use aula_proto::Status;
use aula_proto::status_query;

use crate::config_rpc::TimedKeyEvent;
use crate::config_rpc::execute_config_req;
use crate::handle::Cmd;
use crate::handle::Config;
use crate::handle::DeviceInfo;
use crate::handle::FrameSnapshot;
use crate::handle::Shared;
use crate::state::Action;
use crate::state::Event;
use crate::state::Machine;
use crate::state::step;

/// Timeout for the best-effort device-info reads (`0x05`, `0x4a`) on
/// the loop thread. A miss keeps the last known values; the next poll
/// retries a minute later.
const DEVICE_INFO_TIMEOUT: Duration = Duration::from_millis(500);

/// Keys the fx engine renders for: every F75 key, Fn included, so the
/// frame the preview shows is exactly the frame the planner sends.
/// `KeyPos` stays usage-based so key presses from `aula-input` (which
/// arrive as HID usages) find their key's position; the parallel LED
/// indexes map each rendered color into the frame, because realtime
/// `0x88` packets address keys by LED index, not usage.
fn render_keys() -> (Vec<KeyPos>, Vec<u8>) {
    F75_ANSI
        .keys
        .iter()
        .map(|key| {
            (
                KeyPos {
                    usage: key.usage,
                    x: key.x,
                    y: key.y,
                },
                key.led,
            )
        })
        .unzip()
}

/// Owns everything the loop thread touches. The handle never sees
/// these; outcomes go back through the pure `step` and the shared
/// status/stats the handle reads.
struct Runner {
    config: Config,
    fx: FxEngine,
    planner: Planner,
    conn: Option<Connection>,
    input: Option<InputSource>,
    audio: Option<AudioSource>,
    keys: Vec<KeyPos>,
    /// LED index per entry in `keys`, same order.
    leds: Vec<u8>,
    scratch: Vec<Rgb>,
    cmd_rx: mpsc::Receiver<Cmd>,
    shared: Arc<Mutex<Shared>>,
    stop_flag: Arc<AtomicBool>,
    started: Instant,
    /// Loop-clock time has been advanced in step with `started`.
    stop_requested: bool,
}

impl Runner {
    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn lock_shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn set_state(&self, machine: Machine) {
        self.lock_shared().state = machine.to_state();
    }

    /// Apply every queued command. Effect and parameter changes apply
    /// directly, as do config requests (executed on this thread, so
    /// their transfers serialize with streaming); a streaming-mode
    /// change cannot, because it alters
    /// what the machine does on future ticks, so it is returned as an
    /// [`Event`] for the caller to feed through `step` (and execute
    /// the result of) between ticks. The shared mode the handle reads
    /// is updated here too, as the handle already updated it when the
    /// command was sent.
    fn drain_commands(&mut self) -> Vec<Event> {
        if self.stop_flag.load(Ordering::SeqCst) {
            self.stop_requested = true;
        }
        let mut events = Vec::new();
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            match cmd {
                Cmd::SetEffect(effect) => self.fx.set_effect(effect),
                Cmd::SetParam(name, value) => {
                    self.fx.set_param(&name, value);
                }
                Cmd::SetBrightness(value) => self.fx.set_brightness(value),
                Cmd::SetGamma(value) => self.fx.set_gamma(value),
                Cmd::SetStreamingMode(mode) => {
                    self.lock_shared().streaming_mode = mode;
                    events.push(Event::SetStreamingMode {
                        mode,
                        now: self.now(),
                    });
                }
                Cmd::Config(req) => {
                    let req = *req;
                    // Config transfers run here, on the loop thread,
                    // so they serialize with `0x88` streaming (which
                    // simply pauses between ticks while one runs).
                    // A successful write changes what the keyboard
                    // shows, so the next frame goes out as a keyframe.
                    let applied = execute_config_req(
                        req,
                        self.config.connect,
                        self.config.writes_enabled,
                        self.conn.as_ref(),
                    );
                    if applied {
                        self.planner.request_keyframe();
                    }
                }
                Cmd::Stop => self.stop_requested = true,
            }
        }
        events
    }

    /// Feed queued key presses and the latest audio bands to the fx
    /// engine, and broadcast every key event (downs and ups alike)
    /// to key subscribers. Both sources are best-effort at open; a
    /// missing one simply never feeds.
    fn feed_inputs(&mut self, t: f32) {
        if let Some(input) = &self.input {
            while let Some(event) = input.try_recv() {
                self.lock_shared().publish_key(TimedKeyEvent {
                    usage: event.usage,
                    down: event.down,
                    at: self.now(),
                });
                if event.down {
                    self.fx.event(&FxEvent::KeyDown {
                        usage: event.usage,
                        t,
                    });
                }
            }
        }
        if let Some(audio) = &self.audio {
            self.fx.event(&FxEvent::Audio {
                bands: audio.bands(),
            });
        }
    }

    /// Render one frame for every key and count it. Each key's color
    /// goes into the frame at its LED index; the fx positions stay
    /// usage-based so input events still find keys by HID usage.
    fn render(&mut self, t: f32) -> Frame {
        if self.scratch.len() < self.keys.len() {
            self.scratch.resize(self.keys.len(), Rgb::new(0, 0, 0));
        }
        self.fx.render(&self.keys, t, &mut self.scratch);
        self.lock_shared().stats.frames_rendered += 1;
        Frame::from_entries(
            self.leds
                .iter()
                .zip(self.scratch.iter())
                .map(|(led, color)| (*led, *color)),
        )
    }

    fn publish(&self, frame: Frame, t: f32) {
        self.lock_shared().publish(FrameSnapshot {
            frame,
            time_secs: t,
        });
    }

    fn count_plan(&self, kind: PlanKind) {
        let mut shared = self.lock_shared();
        match kind {
            PlanKind::Nothing => shared.stats.plans_nothing += 1,
            PlanKind::Delta => shared.stats.plans_delta += 1,
            PlanKind::Keyframe => shared.stats.plans_keyframe += 1,
            PlanKind::Solid => shared.stats.plans_solid += 1,
        }
    }

    /// Discover and open the dongle. Sends nothing: connection state
    /// is established by opening the hidraw node alone.
    fn try_connect(&mut self) -> Event {
        let now = self.now();
        if !self.config.connect {
            // Preview-only mode: pretend the wire is always up.
            return Event::Connected { now };
        }
        let found = match self.config.transport {
            Some(t) => aula_hid::find_transport(t),
            None => aula_hid::find(),
        };
        let opened = found.and_then(|info| Connection::open(&info));
        match opened {
            Ok(conn) => {
                let transport = conn.info().transport;
                let firmware = conn.info().firmware;
                {
                    let mut shared = self.lock_shared();
                    if shared.device_info.transport != Some(transport) {
                        shared.device_info = DeviceInfo::default();
                    }
                    shared.device_info.transport = Some(transport);
                    shared.device_info.firmware = firmware;
                    if transport == Transport::Wired {
                        shared.device_info.battery = None;
                    }
                }
                self.conn = Some(conn);
                Event::Connected { now }
            }
            Err(_) => Event::ConnectFailed { now },
        }
    }

    /// The `PollBattery` action: refresh the battery from a `0x4a`
    /// reply (dongle only), and the model until that is known
    /// (`read_model` works on both transports).
    /// Best-effort by design: a timeout or an unparsable reply keeps
    /// the last known values and leaves the machine alone (a keyboard
    /// asleep at poll time is not a link failure; the next frame send
    /// is what surfaces that).
    fn poll_battery(&mut self) {
        if !self.config.connect {
            return;
        }
        let Some(conn) = &self.conn else {
            return;
        };
        if self.lock_shared().device_info.model.is_none()
            && let Ok(model) = conn.read_model()
        {
            self.lock_shared().device_info.model = Some(model);
        }
        if conn.info().transport == Transport::Dongle
            && let Ok(reply) = conn.request(&status_query(), DEVICE_INFO_TIMEOUT)
            && let Some(status) = Status::from_packet(&reply)
        {
            self.lock_shared().device_info.battery = Some(status.battery_percent);
        }
    }

    /// Send one plan's packets with the configured inter-packet gap.
    /// A failure drops the connection: whatever partial frame went out
    /// is unknown, and recovery re-establishes it with a keyframe.
    fn send_plan(&mut self, packets: &[aula_proto::Packet]) -> Result<(), ()> {
        if !self.config.connect {
            return Ok(());
        }
        let Some(conn) = &self.conn else {
            return Err(());
        };
        for (index, packet) in packets.iter().enumerate() {
            if index > 0 && !self.config.gap.is_zero() {
                std::thread::sleep(self.config.gap);
            }
            match conn.send(packet) {
                Ok(()) => self.lock_shared().stats.packets_sent += 1,
                Err(_) => {
                    self.lock_shared().stats.send_errors += 1;
                    self.conn = None;
                    return Err(());
                }
            }
        }
        Ok(())
    }

    /// Send one planned frame over the connected transport. The
    /// planner's 900 ms keyframe interval keeps wired `0x08` direct
    /// mode alive before its 1 s timeout while skipping unchanged
    /// frames in between.
    fn send_frame(&mut self, frame: &Frame, plan: &aula_proto::Plan) -> Result<(), ()> {
        if plan.kind == PlanKind::Nothing || !self.config.connect {
            return Ok(());
        }
        let Some(transport) = self.conn.as_ref().map(|conn| conn.info().transport) else {
            return Err(());
        };
        match transport {
            Transport::Dongle => self.send_plan(&plan.packets),
            Transport::Wired => {
                let Some(conn) = &self.conn else {
                    return Err(());
                };
                match conn.send_direct_frame(frame) {
                    Ok(()) => {
                        self.lock_shared().stats.packets_sent += 1;
                        Ok(())
                    }
                    Err(_) => {
                        self.lock_shared().stats.send_errors += 1;
                        self.conn = None;
                        Err(())
                    }
                }
            }
        }
    }

    /// Execute actions, feeding outcomes back through `step` until the
    /// queue drains. Returns true when the loop should exit.
    fn execute(&mut self, mut machine: Machine, actions: Vec<Action>) -> (Machine, bool) {
        let mut queue: VecDeque<Action> = actions.into();
        while let Some(action) = queue.pop_front() {
            match action {
                Action::Connect => {
                    let event = self.try_connect();
                    let (next, effects) = step(machine, event);
                    machine = next;
                    self.set_state(machine);
                    queue.extend(effects);
                }
                Action::PollBattery => self.poll_battery(),
                Action::RenderAndSend { keyframe } => {
                    let now = self.now();
                    let t = now.as_secs_f32();
                    self.feed_inputs(t);
                    let frame = self.render(t);
                    self.publish(frame, t);
                    if keyframe {
                        self.planner.request_keyframe();
                    }
                    let plan = self.planner.plan(&frame, now);
                    self.count_plan(plan.kind);
                    if self.send_frame(&frame, &plan).is_err() {
                        let (next, effects) = step(machine, Event::SendFailed { now: self.now() });
                        machine = next;
                        self.set_state(machine);
                        queue.extend(effects);
                    }
                }
                Action::RenderOnly => {
                    let t = self.now().as_secs_f32();
                    self.feed_inputs(t);
                    let frame = self.render(t);
                    self.publish(frame, t);
                }
                Action::Shutdown => return (machine, true),
            }
        }
        (machine, false)
    }

    /// Sleep until `deadline` in short slices so stops and commands
    /// stay responsive. Streaming-mode commands drained along the way
    /// are stepped through the machine (advancing `machine`) and their
    /// actions executed before the sleep continues, so a switch takes
    /// effect between ticks, not at the next one. Returns true when a
    /// stop was requested.
    fn sleep_until(&mut self, deadline: Instant, machine: &mut Machine) -> bool {
        loop {
            for event in self.drain_commands() {
                let (next, effects) = step(*machine, event);
                *machine = next;
                self.set_state(*machine);
                let (next, shutdown) = self.execute(*machine, effects);
                *machine = next;
                if shutdown {
                    return true;
                }
            }
            if self.stop_requested {
                return true;
            }
            let remaining = deadline.checked_duration_since(Instant::now());
            let Some(remaining) = remaining else {
                return false;
            };
            if remaining.is_zero() {
                return false;
            }
            let slice = remaining.min(Duration::from_millis(5));
            std::thread::sleep(slice);
        }
    }

    fn run(mut self) {
        let fps = self.config.fps.clamp(1, 240);
        let interval = Duration::from_secs_f64(1.0 / f64::from(fps));
        let (mut machine, mut actions) = step(Machine::new(self.config.streaming), Event::Start);
        self.set_state(machine);
        let mut deadline = self.started + interval;
        loop {
            let (next, shutdown) = self.execute(machine, std::mem::take(&mut actions));
            machine = next;
            if shutdown {
                break;
            }
            if self.sleep_until(deadline, &mut machine) {
                let (next, effects) = step(machine, Event::Stop);
                machine = next;
                self.set_state(machine);
                let (_, shutdown) = self.execute(machine, effects);
                if shutdown {
                    break;
                }
                break;
            }
            // Advance by one interval; if sending overran it, skip the
            // missed frames instead of bursting to catch up.
            let now = Instant::now();
            deadline = (deadline + interval).max(now + interval);
            let (next, effects) = step(machine, Event::Tick { now: self.now() });
            machine = next;
            self.set_state(machine);
            actions = effects;
        }
        self.set_state(machine);
    }
}

/// Loop-thread entry point. Opens the best-effort inputs, then runs
/// the state machine until stopped.
pub(crate) fn run(
    config: Config,
    cmd_rx: mpsc::Receiver<Cmd>,
    shared: Arc<Mutex<Shared>>,
    stop_flag: Arc<AtomicBool>,
) {
    let mut fx = FxEngine::new(config.effect.clone());
    fx.set_brightness(config.brightness);
    let input = if config.input {
        InputSource::open().ok()
    } else {
        None
    };
    let audio = if config.audio {
        AudioSource::start().ok()
    } else {
        None
    };
    let (keys, leds) = render_keys();
    let runner = Runner {
        config,
        fx,
        planner: Planner::new(),
        conn: None,
        input,
        audio,
        keys,
        leds,
        scratch: Vec::new(),
        cmd_rx,
        shared,
        stop_flag,
        started: Instant::now(),
        stop_requested: false,
    };
    runner.run();
}
