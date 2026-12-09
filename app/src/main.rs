//! Aula Studio: the Rune desktop app for the AULA F75.

#![forbid(unsafe_code)]

mod live;
mod state;
mod view;

use rune::{AppSpec, Tx, Waker};

use live::Live;
use state::{Event, Studio};

/// The studio plus the engine that drives the keyboard. Snapshots and
/// tests run without an engine and render the preview locally.
#[derive(Default)]
pub struct App {
    pub studio: Studio,
    live: Option<Live>,
}

impl App {
    pub fn send(&mut self, event: Event) {
        let cmds = self.studio.step(event);
        if let Some(live) = &self.live {
            live.apply(cmds);
        }
    }
}

/// Headless renders (`--snap`, `--tree`) must not open the keyboard.
fn headless() -> bool {
    std::env::args().any(|a| a.starts_with("--snap") || a.starts_with("--tree"))
}

fn setup(app: &mut App, wake: Waker) {
    if headless() {
        return;
    }
    app.live = Some(Live::start(
        app.studio.effect.clone(),
        app.studio.brightness,
        wake,
    ));
}

fn poll(app: &mut App, t: f64, _tx: &mut Tx) -> bool {
    let Some(live) = &app.live else {
        app.send(Event::Tick(t as f32));
        return true;
    };
    let link = live.link();
    let frame = live.take_frame();
    let link_changed = link != app.studio.link;
    if link_changed {
        app.send(Event::EngineLink(link));
    }
    match frame {
        Some(colors) => {
            app.send(Event::EngineFrame(colors));
            true
        }
        None => link_changed,
    }
}

fn select_effect(id: &str) -> impl Fn(&mut App) + use<> {
    let index = aula_fx::SPECS.iter().position(|s| s.id == id).unwrap_or(0);
    move |app: &mut App| app.send(Event::SelectEffect(index))
}

fn main() {
    rune::run(AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        min_size: Some((1180.0, 720.0)),
        scenes: &[
            ("default", |_| {}),
            ("rainbow", |a| select_effect("rainbow_wave")(a)),
            ("static", |a| select_effect("static")(a)),
            ("starlight", |a| select_effect("starlight")(a)),
        ],
        ..AppSpec::new("Aula", (1360.0, 820.0), App::default, view::view)
    });
}
