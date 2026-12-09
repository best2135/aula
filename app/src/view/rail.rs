//! Left rail: the brand, the sections, and the keyboard's link.

use rune::{El, col, el, row, text};

use super::theme;
use crate::App;
use crate::state::{Event, Link, Section};

fn brand() -> El {
    row()
        .key("brand")
        .gap(11.0)
        .center_y()
        .child(
            el().key("mark")
                .size(34.0, 34.0)
                .radius(10.0)
                .fill(theme::accent())
                .linear_gradient(
                    2.4,
                    [
                        (0.0, rune::oklch(0.6, 0.26, 300.0)),
                        (1.0, rune::oklch(0.72, 0.22, 345.0)),
                    ],
                )
                .shadow(4.0, 14.0, theme::accent().alpha(0.45))
                .center()
                .child(
                    text("A")
                        .key("mark-a")
                        .font(theme::HEADING)
                        .color(theme::text()),
                ),
        )
        .child(
            col()
                .key("brand-text")
                .gap(1.0)
                .child(
                    text("Aula")
                        .key("name")
                        .font(theme::HEADING)
                        .color(theme::text()),
                )
                .child(
                    text("F75 Studio")
                        .key("sub")
                        .font(theme::SMALL)
                        .color(theme::muted()),
                ),
        )
}

fn nav_item(app: &App, section: Section) -> El {
    let active = app.studio.section == section;
    let available = section.available();
    let mut item = row()
        .key(format!("nav-{}", section.label().to_lowercase()))
        .role("tab")
        .label(section.label())
        .checked(active)
        .focusable(available)
        .w_full()
        .h(36.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .justify_between()
        .radius(9.0)
        .fill(if active {
            theme::raised()
        } else {
            theme::rail()
        })
        .motion(rune::tok::motion::SNAPPY)
        .child(
            text(section.label())
                .key("nav-label")
                .font(theme::BODY)
                .color(if active {
                    theme::text()
                } else if available {
                    theme::muted()
                } else {
                    theme::faint()
                })
                .a11y_hidden(),
        );
    if available {
        item = item.on_press(move |app: &mut App| app.send(Event::SelectSection(section)));
    } else {
        item = item.child(
            text("Soon")
                .key("soon")
                .font(theme::OVERLINE)
                .color(theme::faint()),
        );
    }
    item
}

fn link_color(link: Link) -> rune::Color {
    match link {
        Link::Live => theme::live(),
        Link::Asleep => theme::warn(),
        Link::Searching | Link::Preview => theme::faint(),
    }
}

fn device_card(app: &App) -> El {
    let link = app.studio.link;
    let dot = link_color(link);
    col()
        .key("device")
        .role("status")
        .label(link.label())
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme::panel())
        .border(1.0, theme::hairline())
        .child(
            col()
                .key("device-name")
                .gap(2.0)
                .child(
                    text("AULA F75")
                        .key("model")
                        .font(theme::HEADING)
                        .color(theme::text()),
                )
                .child(
                    text("2.4 GHz receiver")
                        .key("transport")
                        .font(theme::SMALL)
                        .color(theme::muted()),
                ),
        )
        .child(
            row()
                .key("link")
                .gap(8.0)
                .center_y()
                .child(
                    el().key("link-dot")
                        .size(8.0, 8.0)
                        .radius(4.0)
                        .fill(dot)
                        .shadow(
                            0.0,
                            8.0,
                            dot.alpha(if link == Link::Live { 0.8 } else { 0.0 }),
                        ),
                )
                .child(
                    text(link.label())
                        .key("link-label")
                        .font(theme::SMALL)
                        .color(theme::text())
                        .a11y_hidden(),
                ),
        )
}

pub fn rail(app: &App) -> El {
    let mut nav = col()
        .key("nav")
        .role("tablist")
        .label("Sections")
        .w_full()
        .gap(4.0);
    for section in Section::ALL {
        nav = nav.child(nav_item(app, section));
    }
    col()
        .key("rail")
        .w(232.0)
        .h_full()
        .px(16.0)
        .pt(22.0)
        .pb(16.0)
        .gap(28.0)
        .fill(theme::rail())
        .border_sides([0.0, 1.0, 0.0, 0.0], theme::hairline())
        .child(brand())
        .child(nav)
        .child(el().key("rail-spacer").grow(1.0))
        .child(device_card(app))
}
