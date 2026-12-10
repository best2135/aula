//! The studio window: a top bar with the tabs, the lit board on the
//! stage, and the current tab's panel on the right.

use std::sync::OnceLock;
use std::time::Instant;

mod board;
mod header;
mod keys;
mod lighting;
mod macros;
mod theme;
mod ui;

use rune::{Cx, El, Key, KeyEvent, ScrollSpec, Tx, col, row};

use crate::App;
use crate::keys::{KeysEvent, action_for_press};
use crate::macros::{MacrosEvent, Mode};
use crate::state::{Event, Tab};

/// The side panel's width.
const PANEL_W: f32 = 380.0;

fn stage(app: &App, cx: &mut Cx<App>) -> El {
    let unit = cx
        .layout_size("stage")
        .map_or(board::DEFAULT_UNIT, board::fit_unit);
    row()
        .key("stage")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(32.0)
        .center()
        .child(board::board(app, unit))
}

fn not_yet(tab: Tab) -> El {
    ui::section("soon", tab.label()).child(ui::note("soon-note", "Not built yet."))
}

fn panel(app: &App) -> El {
    let content = match app.studio.tab {
        Tab::Lighting => lighting::panel(app),
        Tab::Keys => keys::panel(app),
        Tab::Macros => macros::panel(app),
        tab => not_yet(tab),
    };
    col()
        .key("panel")
        .role("region")
        .label(app.studio.tab.label())
        .w(PANEL_W)
        .h_full()
        .fill(theme::panel())
        .border_sides([1.0, 0.0, 0.0, 0.0], theme::line())
        .child(
            col()
                .key(format!("panel-{}", app.studio.tab.label().to_lowercase()))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(content),
        )
}

/// Milliseconds on a monotonic clock, for the waits between recorded
/// presses.
fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// While Keys listens or Macros records, key presses go there before
/// any focused control sees them. Esc ends either.
fn listen(app: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let studio = &app.studio;
    let recording = matches!(studio.macros.mode, Mode::Recording { .. });
    if !studio.keys.listening && !recording {
        return false;
    }
    if tx.key_repeat() {
        return true;
    }
    let pressed = action_for_press(ev);
    let event = match (ev.key == Key::Escape, recording) {
        (true, false) => Some(Event::Keys(KeysEvent::Listen(false))),
        (true, true) => Some(Event::Macros(MacrosEvent::Record(false))),
        (false, false) => pressed.map(|a| Event::Keys(KeysEvent::Assign(a))),
        (false, true) => pressed.map(|tap| {
            Event::Macros(MacrosEvent::Pressed {
                tap,
                at_ms: now_ms(),
            })
        }),
    };
    if let Some(e) = event {
        app.send(e);
    }
    true
}

pub fn view(app: &App, cx: &mut Cx<App>) -> El {
    col()
        .key("window")
        .role("window")
        .label("Aula Studio")
        .w_full()
        .h_full()
        .fill(theme::bg())
        .on_key_preview(listen)
        .child(header::header(app))
        .child(
            row()
                .key("body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(stage(app, cx))
                .child(panel(app)),
        )
}
