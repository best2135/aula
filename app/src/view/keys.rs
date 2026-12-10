//! The Keys panel. Pick a key on the board, then press what it should
//! send, or find it in the list. Changed keys are listed at the bottom.

use aula_proto::{ASSIGNABLE_ACTIONS, ActionCategory, F75_ANSI, Layer};
use rune::{El, col, el, row, text};
use rune_kit::TextInput;

use super::theme;
use super::ui::{self, Tone};
use crate::App;
use crate::keys::KeysEvent;
use crate::state::Event;

const CATEGORIES: [(ActionCategory, &str); 5] = [
    (ActionCategory::Keyboard, "Keys"),
    (ActionCategory::Command, "Shortcuts"),
    (ActionCategory::Media, "Media"),
    (ActionCategory::Mouse, "Mouse"),
    (ActionCategory::System, "System"),
];

fn cap(key: &str, label: impl Into<String>, accent: bool) -> El {
    row()
        .key(key.to_owned())
        .min_w(56.0)
        .h(56.0)
        .px(14.0)
        .center()
        .radius(8.0)
        .fill(theme::raised())
        .border(
            1.0,
            if accent {
                theme::accent()
            } else {
                theme::edge()
            },
        )
        .child(
            text(label.into())
                .key("legend")
                .font(theme::TITLE)
                .color(if accent {
                    theme::accent_soft()
                } else {
                    theme::text()
                }),
        )
}

fn head(app: &App) -> El {
    let keys = &app.studio.keys;
    col()
        .key("keys-head")
        .w_full()
        .px(20.0)
        .pt(18.0)
        .pb(18.0)
        .gap(12.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(ui::segmented(
            "layer",
            &[(Layer::Normal, "Base layer"), (Layer::Fn, "Fn layer")],
            keys.layer,
            |l| Event::Keys(KeysEvent::Layer(l)),
        ))
        .child(ui::note(
            "layer-note",
            match keys.layer {
                Layer::Normal => "What each key does on its own.",
                Layer::Fn => "What each key does while Fn is held.",
            },
        ))
}

fn nothing_selected() -> El {
    col()
        .key("pick")
        .w_full()
        .px(20.0)
        .py(28.0)
        .gap(6.0)
        .child(
            text("Click a key on the board")
                .key("pick-title")
                .font(theme::TITLE)
                .color(theme::text()),
        )
        .child(ui::note(
            "pick-note",
            "Then press the key or shortcut it should send instead, or pick one from a list.",
        ))
}

fn selected(app: &App, index: usize) -> El {
    let keys = &app.studio.keys;
    let key = &F75_ANSI.keys[index];
    let layer = keys.layer;
    let action = keys.action(layer, key.led);
    let changed = keys.is_remapped(layer, key.led);
    let led = key.led;

    let mut swap = row()
        .key("swap")
        .w_full()
        .gap(12.0)
        .center_y()
        .child(cap("from", key.label, false))
        .child(
            text("→")
                .key("arrow")
                .font(theme::TITLE)
                .color(theme::dim()),
        )
        .child(cap("to", action.display_name(), changed))
        .child(el().key("swap-gap").grow(1.0));
    if changed {
        swap = swap.child(ui::button(
            "reset",
            "Reset",
            Tone::Plain,
            move |app: &mut App| app.send(Event::Keys(KeysEvent::Revert(layer, led))),
        ));
    }

    let listening = keys.listening;
    let listen = row()
        .key("listen")
        .role("button")
        .label("Press a key to assign it")
        .focusable(true)
        .w_full()
        .h(52.0)
        .center()
        .radius(8.0)
        .fill(if listening {
            theme::accent().alpha(0.1)
        } else {
            theme::field()
        })
        .border(
            1.0,
            if listening {
                theme::accent()
            } else {
                theme::edge()
            },
        )
        .hover(theme::hover())
        .on_press(move |app: &mut App| app.send(Event::Keys(KeysEvent::Listen(!listening))))
        .child(
            text(if listening {
                "Press a key or shortcut now. Esc cancels."
            } else {
                "Click here, then press a key or shortcut"
            })
            .key("listen-label")
            .font(theme::LABEL)
            .color(if listening {
                theme::accent_soft()
            } else {
                theme::text()
            })
            .a11y_hidden(),
        );

    col()
        .key("selected")
        .w_full()
        .px(20.0)
        .py(18.0)
        .gap(14.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(swap)
        .child(listen)
}

fn choices(app: &App) -> El {
    let keys = &app.studio.keys;
    let query = keys.query.text.trim().to_lowercase();
    let current = app
        .studio
        .selected_key
        .map(|i| keys.action(keys.layer, F75_ANSI.keys[i].led));

    let mut list = row().key("actions").w_full().flex_wrap().gap(4.0);
    let mut shown = 0;
    for a in ASSIGNABLE_ACTIONS {
        let hit = if query.is_empty() {
            a.category == keys.category
        } else {
            a.name.to_lowercase().contains(&query)
        };
        if !hit {
            continue;
        }
        shown += 1;
        let action = a.action;
        let tone = if current == Some(action) {
            Tone::Accent
        } else {
            Tone::Plain
        };
        list = list.child(ui::chip(
            format!("action-{shown}"),
            a.name,
            tone,
            move |app: &mut App| app.send(Event::Keys(KeysEvent::Assign(action))),
        ));
    }

    let mut block = ui::section("choose", "Or choose").child(
        TextInput::new(&keys.query)
            .placeholder("Search: P, volume, click, lock")
            .width(Some(340.0))
            .on_edit(|app: &mut App| &mut app.studio.keys.query)
            .build(&theme::kit())
            .key("search"),
    );
    if query.is_empty() {
        block = block.child(ui::segmented("category", &CATEGORIES, keys.category, |c| {
            Event::Keys(KeysEvent::Category(c))
        }));
    }
    if shown == 0 {
        block.child(ui::note("no-match", "Nothing matches."))
    } else {
        block.child(list)
    }
}

fn changes(app: &App) -> El {
    let keys = &app.studio.keys;
    let changed = keys.remapped();
    let mut block = ui::section("changed", "Changed keys");
    if changed.is_empty() {
        return block.child(ui::note(
            "none-changed",
            "Every key does what it did from the factory.",
        ));
    }
    for (layer, i) in changed {
        let key = &F75_ANSI.keys[i];
        let led = key.led;
        let fn_mark = if layer == Layer::Fn { "Fn + " } else { "" };
        block = block.child(
            ui::spread(&format!("change-{}-{i}", layer.sub()))
                .child(
                    text(format!(
                        "{fn_mark}{}  →  {}",
                        key.label,
                        keys.action(layer, led).display_name()
                    ))
                    .key("what")
                    .font(theme::LABEL)
                    .color(theme::soft()),
                )
                .child(ui::button(
                    "revert",
                    "Revert",
                    Tone::Ghost,
                    move |app: &mut App| app.send(Event::Keys(KeysEvent::Revert(layer, led))),
                )),
        );
    }
    block.child(ui::note(
        "write-note",
        "Kept in Aula Studio for now. Writing keymaps to the F75 is not tested yet.",
    ))
}

pub fn panel(app: &App) -> El {
    let body = col().key("keys").w_full().child(head(app));
    match app.studio.selected_key {
        Some(i) => body
            .child(selected(app, i))
            .child(changes(app))
            .child(choices(app)),
        None => body.child(nothing_selected()).child(changes(app)),
    }
}
