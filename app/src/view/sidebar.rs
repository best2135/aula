//! Left sidebar: the Aula wordmark and the four sections. Only Lighting is
//! live; the others render visibly disabled with a "Soon" badge.

use rune::tok::{Theme, motion, radius, type_};
use rune::{Color, El, col, el, row, text};

use crate::state::{Event, Section, Studio};

fn accent() -> Color {
    rune::tok::accent(0, true)
}

pub fn sidebar(s: &Studio, t: Theme) -> El {
    let mut nav = col().key("nav").w_full().gap(4.0);
    for section in Section::ALL {
        nav = nav.child(nav_row(s, t, section));
    }

    col()
        .key("sidebar")
        .w(204.0)
        .h_full()
        .px(14.0)
        .pt(20.0)
        .pb(16.0)
        .gap(22.0)
        .fill(t.card)
        .child(
            row()
                .key("brand")
                .center_y()
                .gap(10.0)
                .child(
                    el().key("brand-dot")
                        .size(26.0, 26.0)
                        .radius(8.0)
                        .fill(accent())
                        .center()
                        .child(
                            text("A")
                                .key("brand-mark")
                                .font(type_::TITLE)
                                .color(Color::WHITE)
                                .a11y_hidden(),
                        ),
                )
                .child(
                    col()
                        .key("brand-text")
                        .gap(1.0)
                        .child(
                            text("Aula")
                                .key("brand-name")
                                .font(type_::TITLE)
                                .color(t.text),
                        )
                        .child(
                            text("F75 Studio")
                                .key("brand-sub")
                                .font(type_::SECTION)
                                .color(t.text_secondary),
                        ),
                ),
        )
        .child(nav)
        .child(el().key("sidebar-spacer").grow(1.0))
        .child(
            col()
                .key("sidebar-foot")
                .gap(3.0)
                .child(
                    text("Placeholder layout")
                        .key("sidebar-foot-title")
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                )
                .child(
                    text("Real F75 keys arrive with the layout data.")
                        .key("sidebar-foot-body")
                        .w_full()
                        .wrap()
                        .font(type_::LABEL)
                        .color(t.text_secondary.alpha(0.75)),
                ),
        )
}

fn nav_row(s: &Studio, t: Theme, section: Section) -> El {
    let active = s.section == section && section.available();
    let enabled = section.available();
    let label_color = if active || enabled {
        t.text
    } else {
        t.text_secondary.alpha(0.55)
    };

    let dot = if active {
        accent()
    } else if enabled {
        t.text_secondary
    } else {
        t.text_secondary.alpha(0.5)
    };
    let left = row()
        .key("left")
        .center_y()
        .gap(9.0)
        .child(el().key("dot").size(8.0, 8.0).radius(4.0).fill(dot))
        .child(
            text(section.label())
                .key("label")
                .font(type_::TITLE)
                .color(label_color)
                .a11y_hidden(),
        );
    let content = if enabled {
        row().key("row").w_full().center_y().child(left)
    } else {
        row()
            .key("row")
            .w_full()
            .center_y()
            .justify_between()
            .child(left)
            .child(
                el().key("soon")
                    .h(20.0)
                    .px(7.0)
                    .center()
                    .radius(10.0)
                    .fill(t.control_track)
                    .child(
                        text("Soon")
                            .key("soon-label")
                            .font(type_::SECTION)
                            .color(t.text_secondary.alpha(0.8))
                            .a11y_hidden(),
                    ),
            )
    };

    let item = el()
        .key(format!("nav-{}", section.label().to_lowercase()))
        .role("tab")
        .label(section.label())
        .checked(active)
        .w_full()
        .h(36.0)
        .px(10.0)
        .radius(radius::MD)
        .fill(if active {
            accent().alpha(0.20)
        } else {
            Color::TRANSPARENT
        })
        .center_y()
        .child(content);

    if enabled {
        item.focusable(true)
            .hover(t.hover)
            .press(t.press)
            .motion(motion::SNAPPY)
            .on_press(move |s: &mut Studio| {
                s.step(Event::SelectSection(section));
            })
    } else {
        item
    }
}
