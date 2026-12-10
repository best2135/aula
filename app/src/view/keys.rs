//! The Keys panel. Pick a key on the board, then press what it should
//! send, or find it in the grid below. Changed keys sit in between.

use aula_proto::{ASSIGNABLE_ACTIONS, ActionCategory, F75_ANSI, KeyAction, Layer};
use rune::{El, GridTrack, col, el, row, text};
use rune_kit::TextInput;

use super::theme;
use super::ui;
use crate::App;
use crate::keys::{KeysEvent, Source};
use crate::state::Event;

const CATEGORIES: [(ActionCategory, &str); 5] = [
    (ActionCategory::Keyboard, "Keys"),
    (ActionCategory::Command, "Shortcuts"),
    (ActionCategory::Media, "Media"),
    (ActionCategory::Mouse, "Mouse"),
    (ActionCategory::System, "System"),
];

/// A keycap drawn in the panel, sized to its legend.
fn cap(key: &str, label: impl Into<String>, accent: bool) -> El {
    row()
        .key(key.to_owned())
        .min_w(44.0)
        .h(44.0)
        .px(12.0)
        .center()
        .radius(7.0)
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
                .font(theme::HEADING)
                .color(if accent {
                    theme::accent_soft()
                } else {
                    theme::text()
                }),
        )
}

fn layers(app: &App) -> El {
    col()
        .key("keys-head")
        .w_full()
        .px(20.0)
        .py(16.0)
        .gap(10.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(ui::segmented(
            "layer",
            &[(Layer::Normal, "Base layer"), (Layer::Fn, "Fn layer")],
            app.studio.keys.layer,
            |l| Event::Keys(KeysEvent::Layer(l)),
        ))
        .child(source_line(&app.studio.keys.source))
}

/// One line saying whether these are the keyboard's own keys.
fn source_line(source: &Source) -> El {
    let (line, color) = match source {
        Source::Keyboard => ("Read from your keyboard.".to_owned(), theme::muted()),
        Source::Factory => (
            "Factory keymap. Your keyboard's own is read once it connects.".to_owned(),
            theme::muted(),
        ),
        Source::ReadFailed(e) => (
            format!("Could not read your keyboard's keymap ({e}). Showing the factory one."),
            theme::warn(),
        ),
    };
    text(line)
        .key("source")
        .w_full()
        .wrap()
        .font(theme::SMALL)
        .color(color)
}

fn nothing_selected() -> El {
    col()
        .key("pick")
        .w_full()
        .px(20.0)
        .py(24.0)
        .gap(6.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(
            text("Click a key on the board")
                .key("pick-title")
                .font(theme::HEADING)
                .color(theme::text()),
        )
        .child(ui::note(
            "pick-note",
            "Then press what it should send instead, or choose it below.",
        ))
}

fn listen_field(listening: bool) -> El {
    let (label, color) = if listening {
        (
            "Listening. Press a key or shortcut, Esc cancels",
            theme::accent_soft(),
        )
    } else {
        ("Click, then press the new key", theme::muted())
    };
    row()
        .key("listen")
        .role("button")
        .label("Press a key to assign it")
        .focusable(true)
        .w_full()
        .h(38.0)
        .px(12.0)
        .center_y()
        .radius(6.0)
        .fill(theme::field())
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
            text(label)
                .key("listen-label")
                .font(theme::BODY)
                .color(color)
                .a11y_hidden(),
        )
}

fn selected(app: &App, index: usize) -> El {
    let keys = &app.studio.keys;
    let key = &F75_ANSI.keys[index];
    let layer = keys.layer;
    let led = key.led;
    let changed = keys.is_remapped(layer, led);

    let mut swap = row()
        .key("swap")
        .w_full()
        .gap(10.0)
        .center_y()
        .child(cap("from", key.label, false))
        .child(
            text("→")
                .key("arrow")
                .font(theme::HEADING)
                .color(theme::dim()),
        )
        .child(cap(
            "to",
            app.studio.action_label(keys.action(layer, led)),
            changed,
        ))
        .child(el().key("swap-gap").grow(1.0));
    if changed {
        swap = swap.child(ui::button("reset", "Reset", move |app: &mut App| {
            app.send(Event::Keys(KeysEvent::Revert(layer, led)))
        }));
    }
    col()
        .key("selected")
        .w_full()
        .px(20.0)
        .py(18.0)
        .gap(12.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(swap)
        .child(listen_field(keys.listening))
}

fn changes(app: &App) -> Option<El> {
    let keys = &app.studio.keys;
    let changed = keys.remapped();
    if changed.is_empty() {
        return None;
    }
    let mut list = col().key("changed-list").w_full();
    for (layer, i) in &changed {
        let (layer, key) = (*layer, &F75_ANSI.keys[*i]);
        let led = key.led;
        let fn_mark = if layer == Layer::Fn { "Fn + " } else { "" };
        list = list.child(
            ui::spread(&format!("change-{}-{i}", layer.sub()))
                .h(32.0)
                .child(
                    row()
                        .key("what")
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(format!("{fn_mark}{}", key.label))
                                .key("from")
                                .font(theme::LABEL)
                                .color(theme::soft()),
                        )
                        .child(
                            text("→")
                                .key("arrow")
                                .font(theme::LABEL)
                                .color(theme::dim()),
                        )
                        .child(
                            text(app.studio.action_label(keys.action(layer, led)))
                                .key("to")
                                .font(theme::LABEL)
                                .color(theme::accent_soft()),
                        ),
                )
                .child(ui::chip("revert", "Revert", move |app: &mut App| {
                    app.send(Event::Keys(KeysEvent::Revert(layer, led)))
                })),
        );
    }
    Some(
        ui::section(
            "changed",
            &format!("Changed from factory · {}", changed.len()),
        )
        .gap(6.0)
        .child(list)
        .child(ui::note(
            "write-note",
            "Kept in Aula Studio for now. Writing keymaps to the F75 is not tested yet.",
        )),
    )
}

/// Categories as quiet text tabs, underlined when chosen.
fn categories(current: ActionCategory) -> El {
    let mut tabs = row()
        .key("categories")
        .role("tablist")
        .w_full()
        .gap(16.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line());
    for (i, (c, label)) in CATEGORIES.into_iter().enumerate() {
        let on = c == current;
        tabs = tabs.child(
            el().key(format!("category-{i}"))
                .role("tab")
                .label(label)
                .checked(on)
                .focusable(true)
                .h(30.0)
                .center()
                .border_sides(
                    [0.0, 0.0, 1.5, 0.0],
                    if on {
                        theme::text()
                    } else {
                        theme::text().alpha(0.0)
                    },
                )
                .on_press(move |app: &mut App| app.send(Event::Keys(KeysEvent::Category(c))))
                .child(
                    text(label)
                        .key("label")
                        .font(theme::LABEL)
                        .color(if on { theme::text() } else { theme::muted() })
                        .a11y_hidden(),
                ),
        );
    }
    tabs
}

fn cell(n: usize, name: &'static str, action: KeyAction, current: bool) -> El {
    row()
        .key(format!("action-{n}"))
        .role("button")
        .label(name)
        .focusable(true)
        .min_w(0.0)
        .h(32.0)
        .px(6.0)
        .center()
        .radius(5.0)
        .fill(if current {
            theme::accent().alpha(0.12)
        } else {
            theme::field()
        })
        .border(
            1.0,
            if current {
                theme::accent()
            } else {
                theme::field()
            },
        )
        .hover(theme::hover())
        .on_press(move |app: &mut App| app.send(Event::Keys(KeysEvent::Assign(action))))
        .child(
            text(name)
                .key("label")
                .truncate()
                .font(theme::SMALL)
                .color(if current {
                    theme::accent_soft()
                } else {
                    theme::soft()
                })
                .a11y_hidden(),
        )
}

fn choices(app: &App) -> El {
    let keys = &app.studio.keys;
    let query = keys.query.text.trim().to_lowercase();
    let current = app
        .studio
        .selected_key
        .map(|i| keys.action(keys.layer, F75_ANSI.keys[i].led));
    let hits: Vec<_> = ASSIGNABLE_ACTIONS
        .iter()
        .filter(|a| {
            if query.is_empty() {
                a.category == keys.category
            } else {
                a.name.to_lowercase().contains(&query)
            }
        })
        .collect();
    // Single keys pack four to a row; longer names get two.
    let short = hits.iter().all(|a| a.name.chars().count() <= 11);
    let tracks: &[GridTrack] = if short {
        &[
            GridTrack::fr(1.0),
            GridTrack::fr(1.0),
            GridTrack::fr(1.0),
            GridTrack::fr(1.0),
        ]
    } else {
        &[GridTrack::fr(1.0), GridTrack::fr(1.0)]
    };
    let mut grid = el().key("actions").w_full().grid_columns(tracks).gap(4.0);
    for (n, a) in hits.iter().enumerate() {
        grid = grid.child(cell(n, a.name, a.action, current == Some(a.action)));
    }

    let mut block = ui::section("choose", "Choose").child(
        TextInput::new(&keys.query)
            .placeholder("Search every key and action")
            .width(Some(340.0))
            .on_edit(|app: &mut App| &mut app.studio.keys.query)
            .build(&theme::kit())
            .key("search"),
    );
    if query.is_empty() {
        block = block.child(categories(keys.category));
    }
    if hits.is_empty() {
        block.child(ui::note("no-match", "Nothing matches."))
    } else {
        block.child(grid)
    }
}

pub fn panel(app: &App) -> El {
    let mut body = col().key("keys").w_full().child(layers(app));
    body = match app.studio.selected_key {
        Some(i) => body.child(selected(app, i)),
        None => body.child(nothing_selected()),
    };
    if let Some(c) = changes(app) {
        body = body.child(c);
    }
    if app.studio.selected_key.is_some() {
        body = body.child(choices(app));
    }
    body
}
