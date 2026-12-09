//! Print F75 key events as HID usage IDs until interrupted.
//!
//! ```sh
//! cargo run -p aula-input --example keys
//! ```
//!
//! Needs read access to the F75's evdev nodes; see the udev rule
//! in `packaging/70-aula-f75.rules` (README "Setup").

use std::process::ExitCode;

use aula_input::Error;
use aula_input::InputSource;
use aula_input::find_nodes;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("aula-input: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Error> {
    let nodes = find_nodes()?;
    if nodes.is_empty() {
        return Err(Error::NotFound);
    }
    for node in &nodes {
        println!("found {}", node.display());
    }
    let source = InputSource::open_nodes(nodes)?;
    println!("listening for F75 key events (Ctrl-C to stop)...");
    while let Some(event) = source.recv() {
        let direction = if event.down { "down" } else { "up  " };
        println!("usage=0x{:02X} {direction}", event.usage);
    }
    Ok(())
}
