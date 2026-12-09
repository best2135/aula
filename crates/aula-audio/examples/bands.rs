use std::thread;
use std::time::Duration;

use aula_audio::AudioSource;

fn main() {
    let source = match AudioSource::start() {
        Ok(source) => source,
        Err(error) => {
            eprintln!("could not start capture: {error}");
            std::process::exit(1);
        }
    };
    println!(
        "connected to {} at {} Hz; printing bands for a few seconds",
        source.source_name(),
        source.sample_rate()
    );

    for _ in 0..180 {
        let bands = source.bands();
        let mut line = String::with_capacity(16 * 21);
        for &band in &bands {
            let filled = (band.clamp(0.0, 1.0) * 20.0) as usize;
            line.push_str(&format!(
                "{}{}",
                "#".repeat(filled),
                " ".repeat(20 - filled)
            ));
            line.push('|');
        }
        println!("{line}");
        thread::sleep(Duration::from_millis(16));
    }

    drop(source);
    println!("stopped");
}
