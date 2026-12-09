mod parse;

use std::process::ExitCode;
use std::time::Duration;

use aula_hid::{Connection, DeviceInfo, Error, Transport, discover, find};
use aula_proto::{Model, Packet, model_query, per_key, solid};
use clap::{Parser, Subcommand};

const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const REPLY_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Parser)]
#[command(name = "aula", about = "Probe and light an AULA F75/F99 keyboard")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List discovered keyboards.
    List,
    /// Print the connected keyboard's model.
    Probe,
    /// Set one solid color on every key: `aula color ff0000`.
    Color {
        /// Color as `RRGGBB`.
        rgb: String,
    },
    /// Set per-key colors: `aula keys 00ff00 2c` (usages in hex).
    Keys {
        /// Color as `RRGGBB`, applied to every listed key.
        rgb: String,
        /// HID usage IDs in hex, e.g. `2c` for Space.
        usages: Vec<String>,
    },
    /// Send one raw 20-byte packet. Only command bytes documented in
    /// `docs/protocol/wireless.md` (05, 07, 88) are allowed.
    Raw {
        /// Packet bytes in hex, one argument or several.
        hex: Vec<String>,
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
    match run(cli.command) {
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

fn open_first() -> Result<Connection, RunError> {
    let device = find().map_err(RunError::from)?;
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

fn run(command: Command) -> Result<(), RunError> {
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
        Command::Probe => {
            let conn = open_first()?;
            print_device(conn.info());
            let reply = conn
                .request(&model_query(), PROBE_TIMEOUT)
                .map_err(RunError::from)?;
            match Model::from_reply(&reply) {
                Some(Model::F75) => println!("F75"),
                Some(Model::F99) => println!("F99"),
                Some(Model::Unknown(id)) => println!("unknown model 0x{id:02x}"),
                None => println!("unexpected reply: {reply:?}"),
            }
            Ok(())
        }
        Command::Color { rgb } => {
            let color = parse::parse_rgb(&rgb).map_err(RunError::from)?;
            let conn = open_first()?;
            print_device(conn.info());
            send_and_observe(&conn, &solid(color))
        }
        Command::Keys { rgb, usages } => {
            if usages.is_empty() {
                return Err("keys needs at least one HID usage".to_string().into());
            }
            let color = parse::parse_rgb(&rgb).map_err(RunError::from)?;
            let mut keys = Vec::with_capacity(usages.len());
            for usage in &usages {
                keys.push(parse::parse_usage(usage).map_err(RunError::from)?);
            }
            let conn = open_first()?;
            print_device(conn.info());
            let packets = per_key([(color, keys.as_slice())]);
            for packet in &packets {
                conn.send(packet).map_err(RunError::from)?;
                println!("sent: {packet:?}");
            }
            observe_reply(&conn)
        }
        Command::Raw { hex } => {
            let bytes = parse::parse_hex_bytes(&hex).map_err(RunError::from)?;
            let packet = parse::validate_raw(&bytes).map_err(RunError::from)?;
            let conn = open_first()?;
            print_device(conn.info());
            send_and_observe(&conn, &packet)
        }
    }
}
