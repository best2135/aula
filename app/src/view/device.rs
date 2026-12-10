//! The Device panel: what the keyboard is and how it is connected, then
//! a key test that reads presses from the F75 itself.

use aula_proto::F75_ANSI;
use rune::{El, col, el, row, text};

use super::{theme, ui};
use crate::App;
use crate::state::{Event, Link};

const BATTERY_CELLS: usize = 10;

fn battery(app: &App) -> El {
    let facts = &app.studio.facts;
    let block = ui::section("battery", "Battery");
    let Some(pct) = facts.battery else {
        let why = if facts.transport == Some("USB cable") {
            "The wired connection has no battery report."
        } else {
            "Shows once the receiver reports it."
        };
        return block.child(ui::note("battery-note", why));
    };
    let lit = (usize::from(pct) * BATTERY_CELLS).div_ceil(100);
    let low = pct <= 15;
    let mut cells = row().key("cells").gap(3.0).h(22.0);
    for i in 0..BATTERY_CELLS {
        cells = cells.child(
            el().key(format!("cell-{i}"))
                .w(14.0)
                .h_full()
                .radius(3.0)
                .fill(match (i < lit, low) {
                    (true, true) => theme::warn(),
                    (true, false) => theme::text(),
                    _ => theme::text().alpha(0.1),
                }),
        );
    }
    block.child(
        ui::spread("battery-row").child(cells).child(
            text(format!("{pct}%"))
                .key("pct")
                .font(theme::TITLE)
                .color(if low { theme::warn() } else { theme::text() }),
        ),
    )
}

fn fact(key: &str, label: &str, value: Option<&str>) -> El {
    ui::spread(key)
        .h(28.0)
        .child(
            text(label.to_owned())
                .key("label")
                .font(theme::LABEL)
                .color(theme::muted()),
        )
        .child(
            text(value.unwrap_or("Unknown").to_owned())
                .key("value")
                .font(theme::LABEL)
                .color(if value.is_some() {
                    theme::text()
                } else {
                    theme::dim()
                }),
        )
}

fn about(app: &App) -> El {
    let facts = &app.studio.facts;
    let link = app.studio.link;
    col()
        .key("about")
        .w_full()
        .px(20.0)
        .py(18.0)
        .gap(4.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(
            text(facts.model.clone().unwrap_or_else(|| "AULA F75".to_owned()))
                .key("model")
                .font(theme::TITLE)
                .color(theme::text()),
        )
        .child(
            text(link.label())
                .key("link")
                .pb(8.0)
                .font(theme::BODY)
                .color(match link {
                    Link::Live => theme::soft(),
                    Link::Asleep => theme::warn(),
                    _ => theme::muted(),
                }),
        )
        .child(fact("transport", "Connection", facts.transport))
        .child(fact("firmware", "Firmware", facts.firmware.as_deref()))
}

fn recent_cap(n: usize, label: &'static str, newest: bool) -> El {
    row()
        .key(format!("recent-{n}"))
        .min_w(30.0)
        .h(30.0)
        .px(8.0)
        .center()
        .radius(5.0)
        .fill(theme::raised())
        .border(1.0, if newest { theme::text() } else { theme::line() })
        .child(
            text(label)
                .key("legend")
                .font(theme::SMALL)
                .color(if newest {
                    theme::text()
                } else {
                    theme::muted()
                }),
        )
}

fn key_test(app: &App) -> El {
    let t = &app.studio.key_test;
    let n = F75_ANSI.keys.len();
    let mut block = ui::section("key-test", "Key test").child(ui::note(
        "test-note",
        if app.studio.link == Link::Preview {
            "Reads presses straight from the F75, so it runs when Aula Studio is connected to the keyboard."
        } else {
            "Press keys on the F75. Each lights on the board and warms with use. A key that stays dark is not reaching the computer."
        },
    ));
    block = block.child(
        ui::spread("test-stats")
            .child(
                text(format!("{} of {n} keys · {} presses", t.tested(), t.total))
                    .key("stats")
                    .font(theme::LABEL)
                    .color(theme::soft()),
            )
            .child(ui::chip("reset", "Reset", |app: &mut App| {
                app.send(Event::ResetKeyTest)
            })),
    );
    if !t.recent.is_empty() {
        let mut caps = row().key("recent").w_full().flex_wrap().gap(4.0);
        for (n, &i) in t.recent.iter().enumerate() {
            caps = caps.child(recent_cap(n, F75_ANSI.keys[i].label, n == 0));
        }
        block = block.child(caps);
    }
    block
}

pub fn panel(app: &App) -> El {
    col()
        .key("device")
        .w_full()
        .child(about(app))
        .child(battery(app))
        .child(key_test(app))
}
