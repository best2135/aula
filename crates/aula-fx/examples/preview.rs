//! Render a timeline strip per effect (3 seconds, 13 snapshots) on a
//! 16x6 grid to PNG files in the directory given as argv[1].
//!
//! Usage: cargo run -p aula-fx --example preview -- <dir>

use std::io::BufWriter;
use std::path::Path;

use aula_fx::Effect;
use aula_fx::Engine;
use aula_fx::Event;
use aula_fx::KeyPos;
use aula_proto::Rgb;

const COLS: usize = 16;
const ROWS: usize = 6;
const CELL: u32 = 22;
const GAP: u32 = 4;
const FRAME_PAD: u32 = 10;
const SAMPLES: usize = 13;
const DURATION: f32 = 3.0;

fn grid() -> Vec<KeyPos> {
    let mut keys = Vec::with_capacity(COLS * ROWS);
    for y in 0..ROWS {
        for x in 0..COLS {
            keys.push(KeyPos {
                usage: ((y * COLS + x) + 1) as u8,
                x: x as f32,
                y: y as f32,
            });
        }
    }
    keys
}

fn usage_at(x: usize, y: usize) -> u8 {
    ((y * COLS + x) + 1) as u8
}

fn inject(engine: &mut Engine, id: &str, t: f32) {
    match id {
        "ripple" | "heatmap" => {
            // Presses at sample boundaries so rings/heat are visible.
            let presses: [(f32, usize, usize); 4] =
                [(0.0, 2, 2), (0.75, 11, 3), (1.5, 7, 1), (2.25, 13, 4)];
            for (pt, x, y) in presses {
                if (t - pt).abs() < 1e-4 {
                    engine.event(&Event::KeyDown {
                        usage: usage_at(x, y),
                        t,
                    });
                }
            }
        }
        "audio_bars" => {
            let mut bands = [0.0f32; 16];
            for (i, b) in bands.iter_mut().enumerate() {
                let v = 0.45
                    + 0.35 * (t * 2.6 - i as f32 * 0.55).sin()
                    + 0.2 * (t * 7.0 + i as f32 * 0.9).sin();
                *b = v.clamp(0.0, 1.0);
            }
            // Beat pulse lifts the low bands every second.
            let beat = (-((t % 1.0) * 9.0)).exp();
            for b in bands.iter_mut().take(4) {
                *b = (*b + beat * 0.5).clamp(0.0, 1.0);
            }
            engine.event(&Event::Audio { bands });
        }
        _ => {}
    }
}

fn frame_size() -> (u32, u32) {
    let w = COLS as u32 * (CELL + GAP) + GAP + FRAME_PAD * 2;
    let h = ROWS as u32 * (CELL + GAP) + GAP + FRAME_PAD * 2;
    (w, h)
}

fn render_strip(spec_id: &'static str, keys: &[KeyPos]) -> (u32, u32, Vec<u8>) {
    let (fw, fh) = frame_size();
    let width = fw * SAMPLES as u32 + GAP * (SAMPLES as u32 - 1);
    let height = fh;
    let mut img = vec![18u8; (width * height * 3) as usize];
    for px in img.chunks_mut(3) {
        px.copy_from_slice(&[12, 12, 18]);
    }

    let mut engine = Engine::new(Effect::by_id(spec_id).unwrap_or_default());
    let mut frame = vec![Rgb::new(0, 0, 0); keys.len()];
    for s in 0..SAMPLES {
        let t = DURATION * s as f32 / (SAMPLES - 1) as f32;
        inject(&mut engine, spec_id, t);
        engine.render(keys, t, &mut frame);
        let ox = s as u32 * (fw + GAP) + FRAME_PAD;
        let oy = FRAME_PAD;
        for y in 0..ROWS {
            for x in 0..COLS {
                let c = frame[y * COLS + x];
                let cx0 = ox + x as u32 * (CELL + GAP) + GAP;
                let cy0 = oy + y as u32 * (CELL + GAP) + GAP;
                for dy in 0..CELL {
                    for dx in 0..CELL {
                        // Rounded-ish key cap: darken near corners.
                        let edge = dx.min(dy).min(CELL - 1 - dx).min(CELL - 1 - dy);
                        let shade = if edge < 2 { 0.55 } else { 1.0 };
                        let i = (((cy0 + dy) * width + (cx0 + dx)) * 3) as usize;
                        img[i] = (f32::from(c.r) * shade) as u8;
                        img[i + 1] = (f32::from(c.g) * shade) as u8;
                        img[i + 2] = (f32::from(c.b) * shade) as u8;
                    }
                }
            }
        }
    }
    (width, height, img)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(dir) = args.get(1) else {
        eprintln!("usage: preview <output-dir>");
        std::process::exit(2);
    };
    let dir = Path::new(dir);
    if let Err(e) = std::fs::create_dir_all(dir) {
        eprintln!("cannot create {dir:?}: {e}");
        std::process::exit(1);
    }
    let keys = grid();
    for spec in aula_fx::SPECS {
        let (w, h, img) = render_strip(spec.id, &keys);
        let path = dir.join(format!("{}.png", spec.id));
        let file = match std::fs::File::create(&path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("cannot create {path:?}: {e}");
                std::process::exit(1);
            }
        };
        let mut encoder = png::Encoder::new(BufWriter::new(file), w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = match encoder.write_header() {
            Ok(w) => w,
            Err(e) => {
                eprintln!("png header {path:?}: {e}");
                std::process::exit(1);
            }
        };
        if let Err(e) = writer.write_image_data(&img) {
            eprintln!("png data {path:?}: {e}");
            std::process::exit(1);
        }
        println!("wrote {}", path.display());
    }
}
