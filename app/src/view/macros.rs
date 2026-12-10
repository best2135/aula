//! The Macros panel: the list, then the selected macro's recorder,
//! steps, key and repeat.

use aula_proto::{F75_ANSI, Repeat};
use rune::{El, col, el, row, text};
use rune_kit::TextInput;

use super::{theme, ui};
use crate::App;
use crate::macros::{MacrosEvent, Mode, Recipe, Step};
use crate::state::Event;

fn send(e: MacrosEvent) -> impl Fn(&mut App) + 'static {
    move |app: &mut App| app.send(Event::Macros(e.clone()))
}

/// The key that runs macro `index`, by its legend.
fn runs_on(app: &App, index: usize) -> Option<&'static str> {
    app.studio
        .keys
        .macro_keys(index)
        .first()
        .map(|&(_, i)| F75_ANSI.keys[i].label)
}

fn summary(app: &App, index: usize, m: &Recipe) -> String {
    let taps = match m.taps() {
        0 => "Empty".to_owned(),
        1 => "1 key".to_owned(),
        n => format!("{n} keys"),
    };
    match runs_on(app, index) {
        Some(key) => format!("{taps} · runs on {key}"),
        None => taps,
    }
}

fn list(app: &App) -> El {
    let macros = &app.studio.macros;
    let block = col()
        .key("macro-list")
        .w_full()
        .px(20.0)
        .py(16.0)
        .gap(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(
            ui::spread("list-head")
                .child(ui::overline("Macros"))
                .child(ui::chip("new", "New macro", send(MacrosEvent::New))),
        );
    if macros.list.is_empty() {
        return block.child(ui::note(
            "empty",
            "A macro types a sequence of keys when you press one key. Make one, record it, then choose the key that runs it.",
        ));
    }
    let mut rows = col().key("rows").w_full().gap(2.0);
    for (i, m) in macros.list.iter().enumerate() {
        let on = macros.selected == Some(i);
        rows = rows.child(
            col()
                .key(format!("macro-{i}"))
                .role("radio")
                .label(m.name.clone())
                .checked(on)
                .focusable(true)
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(2.0)
                .radius(6.0)
                .fill(if on { theme::raised() } else { theme::panel() })
                .border(1.0, if on { theme::edge() } else { theme::panel() })
                .hover(theme::hover())
                .on_press(send(MacrosEvent::Select(i)))
                .child(
                    text(m.name.clone())
                        .key("name")
                        .font(theme::LABEL)
                        .color(theme::text()),
                )
                .child(
                    text(summary(app, i, m))
                        .key("summary")
                        .font(theme::SMALL)
                        .color(theme::muted()),
                ),
        );
    }
    block.child(rows)
}

fn recorder(app: &App) -> El {
    let macros = &app.studio.macros;
    let recording = matches!(macros.mode, Mode::Recording { .. });
    let button = row()
        .key("record")
        .role("button")
        .label(if recording {
            "Stop recording"
        } else {
            "Record"
        })
        .focusable(true)
        .w_full()
        .h(40.0)
        .center()
        .radius(6.0)
        .fill(if recording {
            theme::accent()
        } else {
            theme::field()
        })
        .border(
            1.0,
            if recording {
                theme::accent()
            } else {
                theme::edge()
            },
        )
        .hover(theme::hover())
        .on_press(send(MacrosEvent::Record(!recording)))
        .child(
            text(if recording {
                "Stop recording"
            } else {
                "Record"
            })
            .key("label")
            .font(theme::LABEL)
            .color(if recording {
                theme::ink()
            } else {
                theme::text()
            })
            .a11y_hidden(),
        );
    col()
        .key("recorder")
        .w_full()
        .px(20.0)
        .py(16.0)
        .gap(10.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(
            TextInput::new(&macros.name)
                .placeholder("Name")
                .width(Some(340.0))
                .on_edit(|app: &mut App| &mut app.studio.macros.name)
                .build(&theme::kit())
                .key("name")
                .on_input_change(|app: &mut App, _| app.send(Event::Macros(MacrosEvent::Renamed))),
        )
        .child(button)
        .child(ui::note(
            "record-note",
            if recording {
                "Type the keys now. The pauses between them are kept. Esc stops."
            } else {
                "Recording adds to the end of the steps."
            },
        ))
}

fn step_row(app: &App, n: usize, step: Step) -> El {
    let what = match step {
        Step::Tap(action) => text(app.studio.action_label(action))
            .key("what")
            .font(theme::LABEL)
            .color(theme::text()),
        Step::Wait(ms) => text(format!("Wait {ms} ms"))
            .key("what")
            .font(theme::LABEL)
            .color(theme::muted()),
    };
    let mut tools = row().key("tools").gap(2.0).center_y();
    if matches!(step, Step::Wait(_)) {
        tools = tools
            .child(ui::chip("shorter", "−", send(MacrosEvent::Nudge(n, false))))
            .child(ui::chip("longer", "+", send(MacrosEvent::Nudge(n, true))));
    }
    tools = tools.child(ui::chip("remove", "×", send(MacrosEvent::RemoveStep(n))));
    ui::spread(&format!("step-{n}"))
        .h(32.0)
        .child(
            row()
                .key("left")
                .gap(10.0)
                .center_y()
                .child(
                    text(format!("{}", n + 1))
                        .key("n")
                        .w(18.0)
                        .font(theme::SMALL)
                        .color(theme::dim()),
                )
                .child(what),
        )
        .child(tools)
}

fn steps(app: &App, m: &Recipe) -> El {
    let mut block = ui::section("steps", &format!("Steps · {}", m.steps.len())).gap(4.0);
    if m.steps.is_empty() {
        return block.child(ui::note("no-steps", "Nothing yet. Press Record and type."));
    }
    for (n, s) in m.steps.iter().enumerate() {
        block = block.child(step_row(app, n, *s));
    }
    block
}

fn key_and_repeat(app: &App, index: usize, m: &Recipe) -> El {
    let choosing = app.studio.macros.mode == Mode::Choosing;
    let key = runs_on(app, index);
    let current = match key {
        _ if choosing => text("Click a key on the board")
            .key("key")
            .font(theme::LABEL)
            .color(theme::accent_soft()),
        Some(k) => text(k).key("key").font(theme::LABEL).color(theme::text()),
        None => text("No key yet")
            .key("key")
            .font(theme::LABEL)
            .color(theme::muted()),
    };
    let action = if choosing {
        ui::chip("choose", "Cancel", send(MacrosEvent::ChooseKey(false)))
    } else {
        ui::chip(
            "choose",
            if key.is_some() {
                "Change"
            } else {
                "Choose key"
            },
            send(MacrosEvent::ChooseKey(true)),
        )
    };
    ui::section("runs-on", "Runs on")
        .child(ui::spread("key-row").child(current).child(action))
        .child(ui::overline("Repeat"))
        .child(ui::segmented(
            "repeat",
            &[
                (Repeat::Times(1), "Once"),
                (Repeat::UntilReleased, "While held"),
                (Repeat::UntilAnyKeyPressed, "Until a key"),
            ],
            m.repeat,
            |r| Event::Macros(MacrosEvent::SetRepeat(r)),
        ))
}

pub fn panel(app: &App) -> El {
    let macros = &app.studio.macros;
    let mut body = col().key("macros").w_full().child(list(app));
    if let (Some(i), Some(m)) = (macros.selected, macros.current()) {
        body = body
            .child(recorder(app))
            .child(steps(app, m))
            .child(key_and_repeat(app, i, m))
            .child(
                col()
                    .key("foot")
                    .w_full()
                    .px(20.0)
                    .py(16.0)
                    .gap(10.0)
                    .child(ui::note(
                        "write-note",
                        "Kept in Aula Studio for now. Writing macros to the F75 is not tested yet.",
                    ))
                    .child(el().key("delete-row").child(ui::chip(
                        "delete",
                        "Delete macro",
                        send(MacrosEvent::Delete),
                    ))),
            );
    }
    body
}
