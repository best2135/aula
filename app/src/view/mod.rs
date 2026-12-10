//! The studio window: a top bar with the tabs, the lit board on the
//! stage, and the current tab's panel on the right.

mod board;
mod header;
mod keys;
mod lighting;
mod theme;
mod ui;

use rune::{Cx, El, Key, KeyEvent, ScrollSpec, Tx, col, row};

use crate::App;
use crate::keys::{KeysEvent, action_for_press};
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

/// While the Keys panel listens, the next key pressed anywhere is the
/// one assigned, before any focused control sees it.
fn listen(app: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !app.studio.keys.listening || tx.key_repeat() {
        return app.studio.keys.listening;
    }
    match ev.key {
        Key::Escape => app.send(Event::Keys(KeysEvent::Listen(false))),
        _ => {
            if let Some(action) = action_for_press(ev) {
                app.send(Event::Keys(KeysEvent::Assign(action)));
            }
        }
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
