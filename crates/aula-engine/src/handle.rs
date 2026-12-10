//! The handle the rest of the app (and the CLI) drives the loop with.
//!
//! [`EngineHandle::start`] spawns the loop thread; every method on the
//! handle is a short channel send or a short lock, never a wait on the
//! loop. Dropping the handle stops the loop and joins its thread.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::thread;

use aula_fx::Effect;
use aula_fx::ParamValue;
use aula_hid::FirmwareVersion;
use aula_proto::ColorTable;
use aula_proto::Frame;
use aula_proto::Keymap;
use aula_proto::Layer;
use aula_proto::LedBlock;
use aula_proto::Model;
use aula_proto::RgbTable;

use crate::config_rpc::ConfigReq;
use crate::config_rpc::DeviceConfig;
use crate::config_rpc::DeviceOpError;
use crate::config_rpc::TimedKeyEvent;
use crate::state::State;
use crate::state::StreamingMode;

/// Latest rendered frame, for on-screen previews.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSnapshot {
    /// The rendered colors, by LED index.
    pub frame: Frame,
    /// Loop-clock time the frame was rendered, in seconds.
    pub time_secs: f32,
}

/// Counters since the loop started. The CLI diffs these once a second
/// to print per-second stats; the UI can read totals at any time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Frames rendered (sent or preview-only).
    pub frames_rendered: u64,
    /// Packets written to the dongle without error.
    pub packets_sent: u64,
    /// Packet sends that failed. One failure also drops the machine to
    /// its retry state, so this stays small unless the link is bad.
    pub send_errors: u64,
    /// Plans of each kind, as counted from `aula_proto::PlanKind`.
    pub plans_nothing: u64,
    /// Plans of each kind, as counted from `aula_proto::PlanKind`.
    pub plans_delta: u64,
    /// Plans of each kind, as counted from `aula_proto::PlanKind`.
    pub plans_keyframe: u64,
    /// Plans of each kind, as counted from `aula_proto::PlanKind`.
    pub plans_solid: u64,
}

/// What the loop thread should be told to do. Applied on the loop
/// thread between ticks, in the order sent.
pub(crate) enum Cmd {
    SetEffect(Effect),
    SetParam(String, ParamValue),
    SetBrightness(f32),
    SetGamma(f32),
    SetStreamingMode(StreamingMode),
    Config(Box<ConfigReq>),
    Stop,
}

/// The latest known facts about the connected keyboard, for a
/// Device screen. Every field starts unknown and is filled in as the
/// loop learns it: firmware from sysfs at connect, model from the
/// first poll after connecting (on both transports), and battery
/// from the first `0x4a` poll after connecting (dongle only).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Keyboard model, once read. Works on both the dongle and the
    /// wired transport.
    pub model: Option<Model>,
    /// USB `bcdDevice` of the device, once discovered.
    pub firmware: Option<FirmwareVersion>,
    /// Battery percent (`0x4a` reply byte 0), once polled. Always
    /// `None` on the wired transport, which has no battery report.
    pub battery: Option<u8>,
    /// Transport the keyboard was reached over, once connected.
    pub transport: Option<aula_hid::Transport>,
}

/// Everything the handle and the loop thread share.
pub(crate) struct Shared {
    pub(crate) state: State,
    pub(crate) stats: Stats,
    pub(crate) device_info: DeviceInfo,
    pub(crate) streaming_mode: StreamingMode,
    /// Source ends of per-subscriber forwarder threads. Sending here
    /// never blocks (unbounded), and a dead subscriber is pruned when
    /// its send fails.
    subscribers: Vec<mpsc::Sender<FrameSnapshot>>,
    /// Ends of key-event subscribers. Sending here never blocks
    /// (unbounded), and a dead subscriber is pruned when its send
    /// fails.
    key_subscribers: Vec<mpsc::Sender<TimedKeyEvent>>,
}

impl Shared {
    fn new(streaming: StreamingMode) -> Shared {
        Shared {
            state: State::Disconnected,
            stats: Stats::default(),
            device_info: DeviceInfo::default(),
            streaming_mode: streaming,
            subscribers: Vec::new(),
            key_subscribers: Vec::new(),
        }
    }

    /// Publish one rendered frame to every live subscriber. Never
    /// blocks: the channels are unbounded and the forwarders collapse
    /// backlogs down to the latest frame.
    pub(crate) fn publish(&mut self, snapshot: FrameSnapshot) {
        self.subscribers
            .retain(|sender| sender.send(snapshot).is_ok());
    }

    /// Publish one key event to every live subscriber. Never blocks:
    /// the channels are unbounded, so a slow subscriber builds a
    /// backlog rather than stalling the loop, and a dropped receiver
    /// is pruned here.
    pub(crate) fn publish_key(&mut self, event: TimedKeyEvent) {
        self.key_subscribers
            .retain(|sender| sender.send(event).is_ok());
    }
}

/// Loop-thread settings, fixed at [`EngineHandle::start`]. Effects,
/// parameters and brightness are changed live through the handle.
#[derive(Clone, Debug)]
pub struct Config {
    /// The effect to render first.
    pub effect: Effect,
    /// Master brightness, `0.0..=1.0`.
    pub brightness: f32,
    /// Target frame rate. Clamped into `1..=240` at start; the loop
    /// drops missed intervals rather than bursting to catch up.
    pub fps: u32,
    /// Sleep between packets of one frame's plan.
    pub gap: std::time::Duration,
    /// Open the dongle and send packets. When false the loop still
    /// renders and publishes frames, but opens nothing and sends
    /// nothing: preview-only mode for the on-screen keyboard.
    pub connect: bool,
    /// Which transport to open. `None` means `aula_hid::find()`,
    /// which prefers wired; `Some(t)` uses
    /// `aula_hid::find_transport(t)`.
    pub transport: Option<aula_hid::Transport>,
    /// Allow config writes to the device (keymap, LED block, color
    /// and RGB tables, macro buffer). Defaults to false: write
    /// operations are rejected before the device is touched, while
    /// reads still work. Fixed at start, like `connect`.
    pub writes_enabled: bool,
    /// Read F75 key presses and feed them to the effect. Best-effort:
    /// if the nodes cannot be opened the loop runs without them.
    pub input: bool,
    /// Capture output audio and feed its bands to the effect.
    /// Best-effort, like `input`.
    pub audio: bool,
    /// Whether rendered frames are streamed to the keyboard
    /// ([`StreamingMode::Software`], the default) or the keyboard's
    /// on-board lighting is left in charge
    /// ([`StreamingMode::Onboard`]: the loop still connects, renders
    /// for previews and polls the battery, but sends no `0x88`
    /// packets). Changed live through
    /// [`EngineHandle::set_streaming_mode`].
    pub streaming: StreamingMode,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            effect: Effect::static_default(),
            brightness: 1.0,
            fps: 30,
            // Measured on the real dongle: a 2 ms gap caps a
            // full-frame effect (~29 packets/frame) near 16 fps,
            // while gap 0 sustained 60 fps with no write errors.
            // See "Throughput" in docs/protocol/wireless.md.
            gap: std::time::Duration::ZERO,
            connect: true,
            transport: None,
            writes_enabled: false,
            input: true,
            audio: true,
            streaming: StreamingMode::Software,
        }
    }
}

/// Handle to the running loop thread. Stops the loop when dropped.
pub struct EngineHandle {
    shared: Arc<Mutex<Shared>>,
    cmd: mpsc::Sender<Cmd>,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl EngineHandle {
    /// Spawn the loop thread with `config` and return its handle.
    /// The loop starts in [`State::Disconnected`] and connects at once.
    pub fn start(config: Config) -> EngineHandle {
        let shared = Arc::new(Mutex::new(Shared::new(config.streaming)));
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_shared = Arc::clone(&shared);
        let thread_stop = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("aula-engine".to_owned())
            .spawn(move || crate::runner::run(config, cmd_rx, thread_shared, thread_stop))
            .ok();
        EngineHandle {
            shared,
            cmd: cmd_tx,
            stop,
            thread,
        }
    }

    fn lock_shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Switch the running effect. Takes effect at the next tick.
    /// Returns false only if the loop thread is already gone.
    pub fn set_effect(&self, effect: Effect) -> bool {
        self.cmd.send(Cmd::SetEffect(effect)).is_ok()
    }

    /// Set one named parameter of the running effect (or a master
    /// parameter such as `brightness` or `gamma`). Unknown names are
    /// ignored by the loop. Returns false only if the loop is gone.
    pub fn set_param(&self, name: &str, value: ParamValue) -> bool {
        self.cmd.send(Cmd::SetParam(name.to_owned(), value)).is_ok()
    }

    /// Set master brightness, clamped to `0.0..=1.0` by the fx engine.
    pub fn set_brightness(&self, value: f32) -> bool {
        self.cmd.send(Cmd::SetBrightness(value)).is_ok()
    }

    /// Set master gamma, clamped by the fx engine.
    pub fn set_gamma(&self, value: f32) -> bool {
        self.cmd.send(Cmd::SetGamma(value)).is_ok()
    }

    /// Switch between streaming rendered frames to the keyboard
    /// ([`StreamingMode::Software`]) and leaving its on-board lighting
    /// in charge ([`StreamingMode::Onboard`]: no `0x88` packets are
    /// sent, while the loop keeps the connection, the preview and the
    /// battery poll alive). Switching back to software while running
    /// forces a full keyframe on the next tick. Takes effect at the
    /// next tick, and is reflected by [`Self::streaming_mode`] at once.
    /// Returns false only if the loop thread is already gone.
    pub fn set_streaming_mode(&self, mode: StreamingMode) -> bool {
        let sent = self.cmd.send(Cmd::SetStreamingMode(mode)).is_ok();
        if sent {
            self.lock_shared().streaming_mode = mode;
        }
        sent
    }

    /// The streaming mode currently in effect (or last requested
    /// through [`Self::set_streaming_mode`]).
    pub fn streaming_mode(&self) -> StreamingMode {
        self.lock_shared().streaming_mode
    }

    /// Subscribe to rendered frames for an on-screen preview.
    ///
    /// Latest-wins: at most one frame is ever queued for the caller,
    /// and a slow caller skips intermediate frames instead of building
    /// a backlog. Receiving never blocks the loop thread. The returned
    /// receiver reports a disconnect once the loop stops.
    pub fn subscribe_frames(&self) -> mpsc::Receiver<FrameSnapshot> {
        let (source_tx, source_rx) = mpsc::channel();
        let (out_tx, out_rx) = mpsc::sync_channel(1);
        self.lock_shared().subscribers.push(source_tx);
        // Forwarder: coalesce everything the loop published into the
        // newest frame, then hand that one frame to the caller. It
        // blocks on the bounded channel, never the loop.
        let _ = thread::Builder::new()
            .name("aula-engine-frames".to_owned())
            .spawn(move || {
                while let Ok(first) = source_rx.recv() {
                    // Collapse any backlog down to the latest frame.
                    let mut latest = first;
                    while let Ok(newer) = source_rx.try_recv() {
                        latest = newer;
                    }
                    if out_tx.send(latest).is_err() {
                        return;
                    }
                }
            });
        out_rx
    }

    /// Subscribe to key presses and releases from the keyboard.
    ///
    /// Every event the loop reads is published here — downs and ups
    /// alike, stamped on the loop clock — in read order. The
    /// channels are unbounded, so subscribing and publishing never
    /// block the loop; a subscriber that falls behind builds a
    /// backlog instead. A dropped receiver is pruned on the next
    /// published event. The receiver reports a disconnect once the
    /// loop stops.
    pub fn subscribe_keys(&self) -> mpsc::Receiver<TimedKeyEvent> {
        let (sender, receiver) = mpsc::channel();
        self.lock_shared().key_subscribers.push(sender);
        receiver
    }

    /// Queue one config operation on the loop thread and return the
    /// receiver its result arrives on. If the loop has already
    /// stopped, the receiver is answered at once with
    /// [`DeviceOpError::LoopStopped`].
    fn send_config<T>(
        &self,
        make: impl FnOnce(mpsc::SyncSender<Result<T, DeviceOpError>>) -> ConfigReq,
    ) -> mpsc::Receiver<Result<T, DeviceOpError>> {
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        let req = make(reply_tx.clone());
        if self.cmd.send(Cmd::Config(Box::new(req))).is_err() {
            let _ = reply_tx.send(Err(DeviceOpError::LoopStopped));
        }
        reply_rx
    }

    /// Read the keyboard's stored configuration (LED block, both
    /// keymap layers, color table group 0, RGB palette) on the loop
    /// thread. The transfer pauses `0x88` streaming until it
    /// finishes; the outcome arrives on the returned receiver.
    pub fn read_device_config(&self) -> mpsc::Receiver<Result<DeviceConfig, DeviceOpError>> {
        self.send_config(|reply| ConfigReq::ReadDeviceConfig { reply })
    }

    /// Read the keyboard's LED settings block on the loop thread.
    pub fn read_led_block(&self) -> mpsc::Receiver<Result<LedBlock, DeviceOpError>> {
        self.send_config(|reply| ConfigReq::ReadLedBlock { reply })
    }

    /// Read one keymap layer (`layer`) on the loop thread.
    pub fn read_keymap(&self, layer: Layer) -> mpsc::Receiver<Result<Keymap, DeviceOpError>> {
        self.send_config(|reply| ConfigReq::ReadKeymap { layer, reply })
    }

    /// Read one per-key color table group on the loop thread.
    pub fn read_color_table(&self, group: u8) -> mpsc::Receiver<Result<ColorTable, DeviceOpError>> {
        self.send_config(|reply| ConfigReq::ReadColorTable { group, reply })
    }

    /// Read the keyboard's RGB palette table on the loop thread.
    pub fn read_rgb_table(&self) -> mpsc::Receiver<Result<RgbTable, DeviceOpError>> {
        self.send_config(|reply| ConfigReq::ReadRgbTable { reply })
    }

    /// Read the keyboard's whole macro buffer on the loop thread.
    pub fn read_macro_buffer(&self) -> mpsc::Receiver<Result<Vec<u8>, DeviceOpError>> {
        self.send_config(|reply| ConfigReq::ReadMacroBuffer { reply })
    }

    /// Write the LED settings block on the loop thread. Rejected
    /// with [`DeviceOpError::WritesDisabled`] unless the loop was
    /// started with `writes_enabled`.
    pub fn write_led_block(&self, block: LedBlock) -> mpsc::Receiver<Result<(), DeviceOpError>> {
        self.send_config(|reply| ConfigReq::WriteLedBlock { block, reply })
    }

    /// Write one keymap layer on the loop thread. Rejected with
    /// [`DeviceOpError::WritesDisabled`] unless writes are enabled.
    pub fn write_keymap(
        &self,
        layer: Layer,
        keymap: Keymap,
    ) -> mpsc::Receiver<Result<(), DeviceOpError>> {
        self.send_config(|reply| ConfigReq::write_keymap(layer, keymap, reply))
    }

    /// Write one per-key color table group on the loop thread.
    /// Rejected with [`DeviceOpError::WritesDisabled`] unless
    /// writes are enabled.
    pub fn write_color_table(
        &self,
        group: u8,
        colors: ColorTable,
    ) -> mpsc::Receiver<Result<(), DeviceOpError>> {
        self.send_config(|reply| ConfigReq::WriteColorTable {
            group,
            colors,
            reply,
        })
    }

    /// Write the RGB palette table on the loop thread. Rejected
    /// with [`DeviceOpError::WritesDisabled`] unless writes are
    /// enabled.
    pub fn write_rgb_table(&self, table: RgbTable) -> mpsc::Receiver<Result<(), DeviceOpError>> {
        self.send_config(|reply| ConfigReq::WriteRgbTable { table, reply })
    }

    /// Write the whole macro buffer on the loop thread. Rejected
    /// with [`DeviceOpError::WritesDisabled`] unless writes are
    /// enabled.
    pub fn write_macro_buffer(&self, buffer: Vec<u8>) -> mpsc::Receiver<Result<(), DeviceOpError>> {
        self.send_config(|reply| ConfigReq::WriteMacroBuffer { buffer, reply })
    }

    /// Write a whole device configuration on the loop thread: LED
    /// block, both keymap layers, color table group 0, RGB palette,
    /// and `macro_buffer` when given. Stops at the first failed
    /// transfer. Rejected with [`DeviceOpError::WritesDisabled`]
    /// unless writes are enabled.
    pub fn apply_device_config(
        &self,
        config: DeviceConfig,
        macro_buffer: Option<Vec<u8>>,
    ) -> mpsc::Receiver<Result<(), DeviceOpError>> {
        self.send_config(|reply| ConfigReq::apply(config, macro_buffer, reply))
    }

    /// The loop's current mode, with the data valid in it.
    pub fn status(&self) -> State {
        self.lock_shared().state
    }

    /// Counters since the loop started.
    pub fn stats(&self) -> Stats {
        self.lock_shared().stats
    }

    /// The latest known model, firmware and battery. Fields stay
    /// `None` until the loop has read them (in preview-only mode,
    /// forever).
    pub fn device_info(&self) -> DeviceInfo {
        self.lock_shared().device_info
    }

    /// Ask the loop to stop. The thread exits at its next tick (and
    /// within a pacing slice); dropping the handle also joins it.
    /// Idempotent: stopping an already-stopped loop does nothing.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.cmd.send(Cmd::Stop);
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        self.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
#[path = "handle_tests.rs"]
mod tests;
