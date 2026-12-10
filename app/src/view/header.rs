//! The top bar: wordmark, the four tabs, and where the lighting goes.

use rune::{El, el, row, text};

use super::theme;
use crate::App;
use crate::state::{Event, Link, Tab};

fn tab(app: &App, tab: Tab) -> El {
    let on = app.studio.tab == tab;
    el().key(format!("tab-{}", tab.label().to_lowercase()))
        .role("tab")
        .label(tab.label())
        .checked(on)
        .focusable(true)
        .h_full()
        .px(14.0)
        .center()
        .border_sides(
            [0.0, 0.0, 2.0, 0.0],
            if on {
                theme::text()
            } else {
                theme::text().alpha(0.0)
            },
        )
        .on_press(move |app: &mut App| app.send(Event::SelectTab(tab)))
        .child(
            text(tab.label())
                .key("label")
                .font(theme::TAB)
                .color(if on { theme::text() } else { theme::muted() })
                .a11y_hidden(),
        )
}

fn link_color(link: Link) -> rune::Color {
    match link {
        Link::Live => theme::soft(),
        Link::Asleep => theme::warn(),
        Link::Searching | Link::Preview => theme::dim(),
    }
}

pub fn header(app: &App) -> El {
    let mut tabs = row()
        .key("tabs")
        .role("tablist")
        .label("Sections")
        .h_full()
        .gap(2.0);
    for t in Tab::ALL {
        tabs = tabs.child(tab(app, t));
    }
    let link = app.studio.link;
    row()
        .key("header")
        .w_full()
        .h(57.0)
        .px(20.0)
        .gap(28.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(
            text("Aula Studio")
                .key("wordmark")
                .font(theme::WORDMARK)
                .color(theme::text()),
        )
        .child(tabs)
        .child(el().key("header-gap").grow(1.0))
        .child(
            text(format!("F75 · {}", link.label()))
                .key("link")
                .role("status")
                .font(theme::SMALL)
                .color(link_color(link)),
        )
}
