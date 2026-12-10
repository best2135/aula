mod parse;
mod profiles;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use aula_engine::{Config, EngineHandle, Stats};
use aula_fx::{Effect, MASTER_PARAMS, ParamDescriptor, ParamValue, SPECS};
use aula_hid::{Connection, DeviceInfo, Error, Transport, discover, find, find_transport};
use aula_proto::Effect as FirmwareEffect;
use aula_proto::{
    ColorTable, F75_ANSI, Keymap, Layer, LedBlock, Model, Packet, Rgb, RgbTable, SleepTimer,
    Status, per_key, solid, status_query,
};
use aula_store::{Profile, ProfileBundle, ProfileId, SCHEMA_VERSION};
use clap::{Parser, Subcommand};

const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const REPLY_TIMEOUT: Duration = Duration::from_millis(500);
/// Default frame rate for `aula play`, matching `aula_engine::Config`.
const DEFAULT_FPS: u32 = 30;
/// Default inter-packet gap for `aula play`, matching `aula_engine::Config`.
const DEFAULT_GAP_MS: u64 = 0;
/// Default per-key pause for `aula identify`.
const DEFAULT_IDENTIFY_DELAY_MS: u64 = 600;

#[derive(Parser)]
#[command(name = "aula", about = "Probe and light an AULA F75/F99 keyboard")]
struct Cli {
    /// Transport to use: `auto`, `wired` or `dongle`.
    #[arg(long, global = true, value_parser = ["auto", "wired", "dongle"], default_value = "auto")]
    transport: String,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List discovered keyboards.
    List,
    /// Print the connected keyboard's model.
    Probe,
    /// Print every key's function for one keymap layer (read-only:
    /// sends only the `0x41` get). `--layer fn` prints the Fn layer.
    Keymap {
        /// Layer to print: `normal` or `fn`.
        #[arg(long = "layer", value_parser = ["normal", "fn"], default_value = "normal")]
        layer: String,
    },
    /// Print the connected keyboard's model, firmware version and
    /// battery (reads only: `0x05` and `0x4a`).
    Info,
    /// Set one solid color on every key: `aula color ff0000`.
    Color {
        /// Color as `RRGGBB`.
        rgb: String,
    },
    /// Set per-key colors: `aula keys 00ff00 space` (key names,
    /// case-insensitive). Raw LED indexes go with `--led 35`.
    Keys {
        /// Color as `RRGGBB`, applied to every listed key.
        rgb: String,
        /// Key names, e.g. `esc`, `f1`, `a`, `space`, `lshift`, `fn`, `up`.
        keys: Vec<String>,
        /// Raw LED indexes, repeatable, e.g. `--led 35` for Space.
        #[arg(long = "led")]
        led: Vec<u8>,
    },
    /// Light one key at a time (that key white, the rest dim blue) in
    /// layout order, printing each key name as it lights. Watch the
    /// board to check the key map.
    Identify {
        /// Pause per key, in milliseconds.
        #[arg(long = "delay-ms", default_value_t = DEFAULT_IDENTIFY_DELAY_MS)]
        delay_ms: u64,
    },
    /// Turn every light off (solid black).
    Off,
    /// Send one raw 20-byte packet. Only command bytes documented in
    /// `docs/protocol/wireless.md` (05, 07, 88) are allowed.
    Raw {
        /// Packet bytes in hex, one argument or several.
        hex: Vec<String>,
    },
    /// Play a lighting effect, streaming frames to the keyboard.
    /// See `aula effects` for effect ids. Runs until Ctrl-C, or for
    /// `--seconds` if given, printing per-second stats either way.
    Play {
        /// Effect id, e.g. `rainbow_wave` or `static`.
        effect: String,
        /// Target frame rate.
        #[arg(long, default_value_t = DEFAULT_FPS)]
        fps: u32,
        /// Sleep between packets of one frame, in milliseconds.
        #[arg(long = "gap-ms", default_value_t = DEFAULT_GAP_MS)]
        gap_ms: u64,
        /// Stop after this many seconds. 0 (the default) runs until
        /// Ctrl-C.
        #[arg(long, default_value_t = 0)]
        seconds: u64,
    },
    /// List effects and their parameters.
    Effects,
    /// Print the keyboard's LED settings block (read-only: GET 0x44).
    Settings,
    /// Print one per-key color table group (read-only: sends only
    /// the get-colors request). Black entries are hidden unless
    /// `--all` is given.
    Colors {
        /// Color table group, `0..=15`.
        #[arg(long = "group", default_value_t = 0)]
        group: u8,
        /// Print black entries too.
        #[arg(long = "all")]
        all: bool,
    },
    /// Print the RGB palette table (read-only: sends only the
    /// get-RGB-table request).
    Palette,
    /// Dump the keyboard's device blocks as a profile bundle JSON
    /// (read-only: sends only get requests).
    Dump {
        /// Name for the dumped profile.
        #[arg(long = "name")]
        name: Option<String>,
        /// Write to this file instead of stdout.
        #[arg(long = "out")]
        out: Option<PathBuf>,
    },
    /// Manage locally stored profiles.
    Profile {
        /// Store directory (defaults to the aula data directory).
        #[arg(long = "dir")]
        dir: Option<PathBuf>,
        #[command(subcommand)]
        command: profiles::ProfileCommand,
    },
}

/// The outcome of a command that talks to the keyboard.
enum RunError {
    /// Exit code 2: no device.
    NotFound,
    /// Exit code 1: a message for stderr.
    Message(String),
    /// Exit code 1: a transport failure.
    Hid(Error),
}

impl From<Error> for RunError {
    fn from(err: Error) -> Self {
        match err {
            Error::NotFound => RunError::NotFound,
            other => RunError::Hid(other),
        }
    }
}

impl From<String> for RunError {
    fn from(msg: String) -> Self {
        RunError::Message(msg)
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let transport = match parse::parse_transport(&cli.transport) {
        Ok(transport) => transport,
        Err(msg) => {
            eprintln!("error: {msg}");
            return ExitCode::from(1);
        }
    };
    match run(cli.command, transport) {
        Ok(()) => ExitCode::from(0),
        Err(RunError::NotFound) => {
            eprintln!("error: no AULA keyboard found");
            ExitCode::from(2)
        }
        Err(RunError::Message(msg)) => {
            eprintln!("error: {msg}");
            ExitCode::from(1)
        }
        Err(RunError::Hid(err)) => {
            eprintln!("error: {err}");
            ExitCode::from(1)
        }
    }
}

fn transport_name(transport: Transport) -> &'static str {
    match transport {
        Transport::Dongle => "dongle",
        Transport::Wired => "wired",
    }
}

fn print_device(device: &DeviceInfo) {
    println!(
        "{} {:04x}:{:04x} {}",
        device.path.display(),
        device.vid,
        device.pid,
        transport_name(device.transport)
    );
}

fn open_first(transport: Option<Transport>) -> Result<Connection, RunError> {
    let device = match transport {
        Some(t) => find_transport(t),
        None => find(),
    }
    .map_err(RunError::from)?;
    Connection::open(&device).map_err(RunError::from)
}

/// Sends a packet, prints it, then listens briefly for any reply.
fn send_and_observe(conn: &Connection, packet: &Packet) -> Result<(), RunError> {
    conn.send(packet).map_err(RunError::from)?;
    println!("sent: {packet:?}");
    observe_reply(conn)
}

fn observe_reply(conn: &Connection) -> Result<(), RunError> {
    match conn.recv(REPLY_TIMEOUT) {
        Ok(reply) => {
            println!("reply: {reply:?}");
            Ok(())
        }
        Err(Error::Timeout) => {
            println!("no reply within {}ms", REPLY_TIMEOUT.as_millis());
            Ok(())
        }
        Err(err) => Err(RunError::from(err)),
    }
}

fn format_param_value(value: &ParamValue) -> String {
    match value {
        ParamValue::Float(v) => format!("{v}"),
        ParamValue::Int(v) => format!("{v}"),
        ParamValue::Bool(v) => format!("{v}"),
        ParamValue::Color(c) => format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b),
    }
}

fn print_param(param: &ParamDescriptor) {
    let range = match param.kind {
        aula_fx::ParamKind::Float | aula_fx::ParamKind::Int => {
            format!(" ({}..={})", param.min, param.max)
        }
        aula_fx::ParamKind::Bool | aula_fx::ParamKind::Color => String::new(),
    };
    println!(
        "  {} [{:?}]{range} = {}",
        param.name,
        param.kind,
        format_param_value(&param.default)
    );
}

fn run_effects() -> Result<(), RunError> {
    for spec in SPECS {
        println!("{} ({})", spec.id, spec.name);
        for param in spec.params {
            print_param(param);
        }
    }
    println!("master (all effects)");
    for param in MASTER_PARAMS {
        print_param(param);
    }
    Ok(())
}

fn stats_delta(now: &Stats, before: &Stats) -> Stats {
    Stats {
        frames_rendered: now.frames_rendered - before.frames_rendered,
        packets_sent: now.packets_sent - before.packets_sent,
        send_errors: now.send_errors - before.send_errors,
        plans_nothing: now.plans_nothing - before.plans_nothing,
        plans_delta: now.plans_delta - before.plans_delta,
        plans_keyframe: now.plans_keyframe - before.plans_keyframe,
        plans_solid: now.plans_solid - before.plans_solid,
    }
}

fn run_play(
    effect: &str,
    fps: u32,
    gap_ms: u64,
    seconds: u64,
    transport: Option<Transport>,
) -> Result<(), RunError> {
    // `aula_engine::Config::transport` will be wired once the parallel
    // engine branch lands.
    let _ = transport;
    // Accept `rainbow-wave` as well as the catalog id `rainbow_wave`.
    let id = effect.replace('-', "_");
    let Some(spec) = Effect::spec(&id) else {
        let known: Vec<&str> = SPECS.iter().map(|s| s.id).collect();
        return Err(format!(
            "unknown effect {effect:?}; known effects: {}",
            known.join(", ")
        )
        .into());
    };
    let config = Config {
        effect: (spec.make)(),
        fps,
        gap: Duration::from_millis(gap_ms),
        ..Config::default()
    };
    let handle = EngineHandle::start(config);
    if seconds > 0 {
        println!(
            "playing {} for {seconds}s at fps={fps} gap={gap_ms}ms",
            spec.id
        );
    } else {
        println!(
            "playing {} at fps={fps} gap={gap_ms}ms (Ctrl-C to stop)",
            spec.id
        );
    }
    let started = std::time::Instant::now();
    let mut before = handle.stats();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let now = handle.stats();
        let delta = stats_delta(&now, &before);
        before = now;
        let avg = if delta.frames_rendered > 0 {
            delta.packets_sent as f64 / delta.frames_rendered as f64
        } else {
            0.0
        };
        println!(
            "t={:>3}s frames={} packets={} errors={} avg_packets_per_frame={avg:.2} \
             plans[nothing={} delta={} keyframe={} solid={}] state={:?}",
            started.elapsed().as_secs(),
            delta.frames_rendered,
            delta.packets_sent,
            delta.send_errors,
            delta.plans_nothing,
            delta.plans_delta,
            delta.plans_keyframe,
            delta.plans_solid,
            handle.status(),
        );
        if seconds > 0 && started.elapsed().as_secs() >= seconds {
            break;
        }
    }
    let total = handle.stats();
    println!(
        "done frames={} packets={} send_errors={} state={:?}",
        total.frames_rendered,
        total.packets_sent,
        total.send_errors,
        handle.status(),
    );
    drop(handle);
    Ok(())
}

fn run_identify(delay_ms: u64, transport: Option<Transport>) -> Result<(), RunError> {
    use std::io::Write;

    let conn = open_first(transport)?;
    print_device(conn.info());
    let white = Rgb::new(255, 255, 255);
    let dim_blue = Rgb::new(0, 0, 64);
    let all_leds: Vec<u8> = F75_ANSI.keys.iter().map(|key| key.led).collect();
    for key in F75_ANSI.keys {
        match conn.info().transport {
            Transport::Wired => {
                let frame = parse::identify_frame(key.led, white, dim_blue);
                conn.send_direct_frame(&frame).map_err(RunError::from)?;
            }
            Transport::Dongle => {
                let others: Vec<u8> = all_leds
                    .iter()
                    .copied()
                    .filter(|&led| led != key.led)
                    .collect();
                let packets = per_key([
                    (white, std::slice::from_ref(&key.led)),
                    (dim_blue, others.as_slice()),
                ]);
                for packet in &packets {
                    conn.send(packet).map_err(RunError::from)?;
                }
            }
        }
        println!("{}", parse::key_name(key.id));
        let _ = std::io::stdout().flush();
        std::thread::sleep(Duration::from_millis(delay_ms));
    }
    Ok(())
}

fn format_effect(effect: FirmwareEffect) -> String {
    match effect {
        FirmwareEffect::Other(raw) => format!("unknown ({raw})"),
        effect => format!("{:?} ({})", effect, effect.byte()),
    }
}

fn format_sleep(sleep: SleepTimer) -> String {
    match sleep {
        SleepTimer::Off => "off (raw 0)".to_string(),
        SleepTimer::Other(raw) => format!("unknown (raw {raw})"),
        sleep => match sleep.seconds() {
            Some(seconds) => format!("{seconds}s (raw {})", sleep.raw()),
            None => format!("raw {}", sleep.raw()),
        },
    }
}

fn format_settings(block: &LedBlock) -> String {
    let mut out = String::new();
    out.push_str(&format!("mode: {}\n", format_effect(block.mode)));
    out.push_str(&format!(
        "custom: {} (raw {})\n",
        block.is_custom(),
        block.custom_flag
    ));
    out.push_str(&format!("sleep: {}\n", format_sleep(block.sleep)));
    out.push_str(&format!(
        "debounce: stage {} (raw {})\n",
        block.debounce_stage(),
        block.debounce_raw()
    ));
    out.push_str(&format!(
        "start_gp (0x0b): {} (0x{:02x})\n",
        block.start_gp(),
        block.start_gp()
    ));
    out.push_str(&format!("combo_value (0x16): {}\n", block.combo_value()));
    out.push_str("slots:\n");
    for (i, slot) in block.slots.iter().enumerate() {
        let Some(effect) = FirmwareEffect::for_slot(i) else {
            continue;
        };
        out.push_str(&format!(
            "  {i} {effect:?}: brightness={} speed={} color={}\n",
            slot.brightness, slot.speed, slot.color_index
        ));
    }
    out
}

/// Reads the LED settings block (GET 0x44) via `aula-hid` and
/// prints its named fields. Read-only: this never sends the 0x04
/// SET command.
fn run_settings(transport: Option<Transport>) -> Result<(), RunError> {
    let conn = open_first(transport)?;
    print_device(conn.info());
    let block = conn.read_led_block().map_err(RunError::from)?;
    print!("{}", format_settings(&block));
    Ok(())
}

fn run_keymap(layer_name: &str, transport: Option<Transport>) -> Result<(), RunError> {
    let layer = parse::parse_layer(layer_name).map_err(RunError::from)?;
    let conn = open_first(transport)?;
    print_device(conn.info());
    let keymap = conn.read_keymap(layer).map_err(RunError::from)?;
    println!("layer {layer_name} ({} entries)", keymap.entries.len());
    for line in parse::format_keymap(&keymap) {
        println!("{line}");
    }
    Ok(())
}

/// Prints one per-key color table group (read-only: only the
/// get-colors request is sent).
fn run_colors(group: u8, all: bool, transport: Option<Transport>) -> Result<(), RunError> {
    let group = parse::validate_color_group(group).map_err(RunError::from)?;
    let conn = open_first(transport)?;
    print_device(conn.info());
    let table = conn.read_color_table(group).map_err(RunError::from)?;
    for line in parse::format_colors(&table, all) {
        println!("{line}");
    }
    Ok(())
}

/// Prints the RGB palette table (read-only: only the
/// get-RGB-table request is sent).
fn run_palette(transport: Option<Transport>) -> Result<(), RunError> {
    let conn = open_first(transport)?;
    print_device(conn.info());
    let table = conn.read_rgb_table().map_err(RunError::from)?;
    for line in parse::format_palette(&table) {
        println!("{line}");
    }
    Ok(())
}

/// Builds the portable profile bundle JSON for device blocks read
/// from the keyboard: profile ID 1 under `name` (falling back to
/// `Device dump` for a blank name), with no macros. Pure: needs no
/// hardware, so unit tests can cover it.
fn build_dump_bundle_json(
    name: &str,
    led_block: &LedBlock,
    normal_layer: &Keymap,
    fn_layer: &Keymap,
    colors: &ColorTable,
    palette: &RgbTable,
) -> Result<String, String> {
    let profile_name = if name.trim().is_empty() {
        "Device dump"
    } else {
        name
    };
    let mut profile = Profile::blank(ProfileId(1), profile_name);
    profile.set_led_block(led_block);
    profile.set_normal_layer(normal_layer);
    profile.set_fn_layer(fn_layer);
    profile.set_colors(colors);
    profile.set_palette(palette);
    let bundle = ProfileBundle {
        schema_version: SCHEMA_VERSION,
        profile,
        macros: Vec::new(),
    };
    serde_json::to_string_pretty(&bundle)
        .map_err(|err| format!("serializing device dump failed: {err}"))
}

/// Reads every device block (read-only: only get requests are
/// sent) and prints or writes the profile bundle JSON.
fn run_dump(
    name: Option<String>,
    out: Option<PathBuf>,
    transport: Option<Transport>,
) -> Result<(), RunError> {
    let conn = open_first(transport)?;
    print_device(conn.info());
    let led_block = conn.read_led_block().map_err(RunError::from)?;
    let normal_layer = conn.read_keymap(Layer::Normal).map_err(RunError::from)?;
    let fn_layer = conn.read_keymap(Layer::Fn).map_err(RunError::from)?;
    let colors = conn.read_color_table(0).map_err(RunError::from)?;
    let palette = conn.read_rgb_table().map_err(RunError::from)?;
    let json = build_dump_bundle_json(
        name.as_deref().unwrap_or("Device dump"),
        &led_block,
        &normal_layer,
        &fn_layer,
        &colors,
        &palette,
    )
    .map_err(RunError::from)?;
    match out {
        Some(path) => {
            std::fs::write(&path, &json).map_err(|err| {
                RunError::Message(format!("writing {} failed: {err}", path.display()))
            })?;
            println!("wrote {}", path.display());
        }
        None => println!("{json}"),
    }
    Ok(())
}

fn run_info(transport: Option<Transport>) -> Result<(), RunError> {
    let conn = open_first(transport)?;
    print_device(conn.info());
    let model = match conn.read_model().map_err(RunError::from)? {
        Model::F75 => "F75".to_string(),
        Model::F99 => "F99".to_string(),
        Model::Unknown(id) => format!("unknown model 0x{id:02x}"),
    };
    println!("model: {model}");
    match conn.info().firmware {
        Some(firmware) => println!("firmware: {firmware}"),
        None => println!("firmware: unknown"),
    }
    if conn.info().transport == Transport::Wired {
        println!("battery: n/a (wired)");
    } else {
        // Battery is best-effort: an asleep keyboard may not answer,
        // which shows as unknown rather than failing the whole report.
        let battery = match conn.request(&status_query(), PROBE_TIMEOUT) {
            Ok(reply) => Status::from_packet(&reply).map(|status| status.battery_percent),
            Err(Error::Timeout) => None,
            Err(err) => return Err(RunError::from(err)),
        };
        match battery {
            Some(percent) => println!("battery: {percent}%"),
            None => println!("battery: unknown"),
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
fn run(command: Command, transport: Option<Transport>) -> Result<(), RunError> {
    match command {
        Command::List => {
            let devices = discover().map_err(RunError::from)?;
            if devices.is_empty() {
                return Err(RunError::NotFound);
            }
            for device in &devices {
                print_device(device);
            }
            Ok(())
        }
        Command::Keymap { layer } => run_keymap(&layer, transport),
        Command::Probe => {
            let conn = open_first(transport)?;
            print_device(conn.info());
            match conn.read_model().map_err(RunError::from)? {
                Model::F75 => println!("F75"),
                Model::F99 => println!("F99"),
                Model::Unknown(id) => println!("unknown model 0x{id:02x}"),
            }
            Ok(())
        }
        Command::Info => run_info(transport),
        Command::Color { rgb } => {
            let color = parse::parse_rgb(&rgb).map_err(RunError::from)?;
            let conn = open_first(transport)?;
            print_device(conn.info());
            match conn.info().transport {
                Transport::Wired => {
                    let frame = parse::solid_frame(color);
                    conn.send_direct_frame(&frame).map_err(RunError::from)?;
                    println!("sent wired direct frame");
                    Ok(())
                }
                Transport::Dongle => send_and_observe(&conn, &solid(color)),
            }
        }
        Command::Keys { rgb, keys, led } => {
            if keys.is_empty() && led.is_empty() {
                return Err(format!(
                    "keys needs at least one key name or --led index; valid names: {}",
                    parse::valid_key_names()
                )
                .into());
            }
            let color = parse::parse_rgb(&rgb).map_err(RunError::from)?;
            let mut leds: Vec<u8> = Vec::with_capacity(keys.len() + led.len());
            for name in &keys {
                let id = parse::parse_key_name(name).map_err(RunError::from)?;
                let Some(key) = F75_ANSI.key(id) else {
                    return Err(format!("key {name:?} is not in the F75 layout").into());
                };
                leds.push(key.led);
            }
            leds.extend(led.iter().copied());
            let conn = open_first(transport)?;
            print_device(conn.info());
            match conn.info().transport {
                Transport::Wired => {
                    let frame = parse::keys_frame(color, &leds);
                    conn.send_direct_frame(&frame).map_err(RunError::from)?;
                    println!("sent wired direct frame");
                    Ok(())
                }
                Transport::Dongle => {
                    let packets = per_key([(color, leds.as_slice())]);
                    for packet in &packets {
                        conn.send(packet).map_err(RunError::from)?;
                        println!("sent: {packet:?}");
                    }
                    observe_reply(&conn)
                }
            }
        }
        Command::Identify { delay_ms } => run_identify(delay_ms, transport),
        Command::Off => {
            let conn = open_first(transport)?;
            print_device(conn.info());
            match conn.info().transport {
                Transport::Wired => {
                    let frame = parse::solid_frame(Rgb::new(0, 0, 0));
                    conn.send_direct_frame(&frame).map_err(RunError::from)?;
                    println!("sent wired direct frame");
                    Ok(())
                }
                Transport::Dongle => send_and_observe(&conn, &solid(Rgb::new(0, 0, 0))),
            }
        }
        Command::Raw { hex } => {
            let bytes = parse::parse_hex_bytes(&hex).map_err(RunError::from)?;
            let packet = parse::validate_raw(&bytes).map_err(RunError::from)?;
            let conn = open_first(transport)?;
            if conn.info().transport == Transport::Wired {
                return Err(RunError::Message(
                    "raw 20-byte packets are only supported on the 2.4G dongle; use --transport dongle"
                        .to_string(),
                ));
            }
            print_device(conn.info());
            send_and_observe(&conn, &packet)
        }
        Command::Play {
            effect,
            fps,
            gap_ms,
            seconds,
        } => run_play(&effect, fps, gap_ms, seconds, transport),
        Command::Effects => run_effects(),
        Command::Settings => run_settings(transport),
        Command::Colors { group, all } => run_colors(group, all, transport),
        Command::Palette => run_palette(transport),
        Command::Dump { name, out } => run_dump(name, out, transport),
        Command::Profile { dir, command } => profiles::run(dir, command).map_err(RunError::from),
    }
}
