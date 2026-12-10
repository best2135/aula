//! Aula Studio: the Rune desktop app for the AULA F75.

#![forbid(unsafe_code)]

mod device;
mod keys;
mod live;
mod macros;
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
    let Some(live) = &mut app.live else {
        app.send(Event::Tick(t as f32));
        return true;
    };
    let link = live.link();
    let frame = live.take_frame();
    let keys = live.take_keys();
    let facts = live.facts();
    let keymaps = live.take_keymaps(link);
    let mut changed = !keys.is_empty() || !keymaps.is_empty();
    for (layer, read) in keymaps {
        app.send(Event::KeymapRead(layer, Box::new(read)));
    }
    if link != app.studio.link {
        app.send(Event::EngineLink(link));
        changed = true;
    }
    if facts != app.studio.facts {
        app.send(Event::EngineFacts(facts));
        changed = true;
    }
    for (usage, down) in keys {
        app.send(Event::F75Key { usage, down });
    }
    if let Some(colors) = frame {
        app.send(Event::EngineFrame(colors));
        changed = true;
    }
    changed
}

fn select_effect(id: &str) -> impl Fn(&mut App) + use<> {
    let index = aula_fx::SPECS.iter().position(|s| s.id == id).unwrap_or(0);
    move |app: &mut App| app.send(Event::SelectEffect(index))
}

/// The Keys tab with M remapped to P and still selected, and Caps Lock
/// remapped to Esc.
fn keys_remapped(app: &mut App) {
    use aula_proto::{F75_ANSI, KeyAction, KeyId};
    use keys::KeysEvent;
    let at = |id| F75_ANSI.keys.iter().position(|k| k.id == id).unwrap_or(0);
    app.send(Event::SelectTab(state::Tab::Keys));
    app.send(Event::SelectKey(at(KeyId::CapsLock)));
    app.send(Event::Keys(KeysEvent::Assign(KeyAction::keyboard(0x29))));
    app.send(Event::SelectKey(at(KeyId::M)));
    app.send(Event::Keys(KeysEvent::Assign(KeyAction::keyboard(0x13))));
}

/// The Macros tab with one recorded macro bound to F5.
fn macros_recorded(app: &mut App) {
    use aula_proto::{F75_ANSI, KeyAction, KeyId};
    use macros::MacrosEvent;
    let f5 = F75_ANSI
        .keys
        .iter()
        .position(|k| k.id == KeyId::F5)
        .unwrap_or(0);
    app.send(Event::SelectTab(state::Tab::Macros));
    app.send(Event::Macros(MacrosEvent::New));
    app.studio.macros.name = rune::TextEdit::new("Reopen tab");
    app.send(Event::Macros(MacrosEvent::Renamed));
    app.send(Event::Macros(MacrosEvent::Record(true)));
    for (tap, at_ms) in [
        (KeyAction::keyboard_with_modifiers(0x03, 0x17), 0),
        (KeyAction::keyboard_with_modifiers(0x01, 0x0f), 420),
        (KeyAction::keyboard(0x28), 610),
    ] {
        app.send(Event::Macros(MacrosEvent::Pressed { tap, at_ms }));
    }
    app.send(Event::Macros(MacrosEvent::Record(false)));
    app.send(Event::Macros(MacrosEvent::ChooseKey(true)));
    app.send(Event::SelectKey(f5));
    app.send(Event::Macros(MacrosEvent::New));
    app.send(Event::Macros(MacrosEvent::Select(0)));
}

/// The Device tab on the USB cable, with the firmware version a real
/// F75 reports there (`research/f75-wired-readback.md`), after some
/// typing, with Shift held.
fn device_tested(app: &mut App) {
    app.send(Event::SelectTab(state::Tab::Device));
    app.send(Event::EngineLink(state::Link::Live));
    app.send(Event::EngineFacts(device::Facts {
        model: Some("AULA F75".to_owned()),
        firmware: Some("V11.0.0".to_owned()),
        transport: Some("USB cable"),
        battery: None,
    }));
    // "the quick brown fox", with extra presses on e and space.
    let usages = [
        0x17, 0x0b, 0x08, 0x2c, 0x14, 0x18, 0x0c, 0x06, 0x0e, 0x2c, 0x05, 0x15, 0x12, 0x1a, 0x11,
        0x2c, 0x09, 0x12, 0x1b, 0x08, 0x08, 0x2c, 0x2c, 0x2a,
    ];
    for usage in usages {
        app.send(Event::F75Key { usage, down: true });
        app.send(Event::F75Key { usage, down: false });
    }
    app.send(Event::F75Key {
        usage: 0xe1,
        down: true,
    });
}

fn main() {
    rune::run(AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        min_size: Some((1180.0, 720.0)),
        fonts: &[include_bytes!("../assets/fonts/InstrumentSans.ttf")],
        families: ("Instrument Sans", "ui-monospace"),
        scenes: &[
            ("default", |_| {}),
            ("rainbow", |a| select_effect("rainbow_wave")(a)),
            ("static", |a| select_effect("static")(a)),
            ("starlight", |a| select_effect("starlight")(a)),
            ("keys", |a| a.send(Event::SelectTab(state::Tab::Keys))),
            ("keys-remapped", keys_remapped),
            ("macros", |a| a.send(Event::SelectTab(state::Tab::Macros))),
            ("macros-recorded", macros_recorded),
            ("device", |a| a.send(Event::SelectTab(state::Tab::Device))),
            ("device-tested", device_tested),
        ],
        ..AppSpec::new("Aula Studio", (1440.0, 900.0), App::default, view::view)
    });
}
