//! The few controls every panel shares: bordered buttons, segmented
//! choices and section blocks. Flat fills and hairlines, no glow.

use rune::{El, col, row, text};

use super::theme;
use crate::App;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Bordered, the default.
    Plain,
    /// Orange outline: live, record or the current target.
    Accent,
    /// No border until hovered.
    Ghost,
}

pub fn button(
    key: impl Into<String>,
    label: impl Into<String>,
    tone: Tone,
    on_press: impl Fn(&mut App) + 'static,
) -> El {
    sized(key, label.into(), tone, 32.0, 12.0, theme::LABEL, on_press)
}

/// A small button for long lists of choices.
pub fn chip(
    key: impl Into<String>,
    label: impl Into<String>,
    tone: Tone,
    on_press: impl Fn(&mut App) + 'static,
) -> El {
    sized(key, label.into(), tone, 26.0, 8.0, theme::SMALL, on_press)
}

fn sized(
    key: impl Into<String>,
    label: String,
    tone: Tone,
    h: f32,
    px: f32,
    font: rune::TextStyle,
    on_press: impl Fn(&mut App) + 'static,
) -> El {
    let (fill, border, color) = match tone {
        Tone::Plain => (theme::wash(), theme::edge(), theme::text()),
        Tone::Accent => (
            theme::accent().alpha(0.1),
            theme::accent(),
            theme::accent_soft(),
        ),
        Tone::Ghost => (
            theme::panel().alpha(0.0),
            theme::panel().alpha(0.0),
            theme::muted(),
        ),
    };
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .h(h)
        .px(px)
        .center()
        .radius(if h < 30.0 { 5.0 } else { 6.0 })
        .fill(fill)
        .border(1.0, border)
        .hover(theme::hover())
        .on_press(on_press)
        .child(
            text(label)
                .key("label")
                .font(font)
                .color(color)
                .a11y_hidden(),
        )
}

/// One choice out of a few, as equal segments inside a hairline groove.
pub fn segmented<T: Copy + PartialEq + 'static>(
    key: &str,
    options: &[(T, &str)],
    current: T,
    pick: fn(T) -> crate::state::Event,
) -> El {
    let mut groove = row()
        .key(key.to_owned())
        .role("radiogroup")
        .w_full()
        .gap(2.0)
        .padding(2.0)
        .radius(8.0)
        .border(1.0, theme::edge());
    for (i, (value, label)) in options.iter().enumerate() {
        let on = *value == current;
        let value = *value;
        groove = groove.child(
            row()
                .key(format!("{key}-{i}"))
                .role("radio")
                .label(*label)
                .checked(on)
                .focusable(true)
                .w(0.0)
                .grow(1.0)
                .h(28.0)
                .center()
                .radius(6.0)
                .fill(if on {
                    theme::text()
                } else {
                    theme::panel().alpha(0.0)
                })
                .hover(theme::hover())
                .motion(rune::tok::motion::SNAPPY)
                .on_press(move |app: &mut App| app.send(pick(value)))
                .child(
                    text(*label)
                        .key("label")
                        .font(theme::LABEL)
                        .color(if on { theme::ink() } else { theme::muted() })
                        .a11y_hidden(),
                ),
        );
    }
    groove
}

/// A panel section: hairline below, an uppercase heading, then content.
pub fn section(key: &str, heading: &str) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .px(20.0)
        .py(18.0)
        .gap(12.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(overline(heading))
}

pub fn overline(s: &str) -> El {
    text(s.to_uppercase())
        .key("heading")
        .font(theme::OVERLINE)
        .color(theme::muted())
}

pub fn note(key: &str, s: impl Into<String>) -> El {
    text(s.into())
        .key(key.to_owned())
        .w_full()
        .wrap()
        .font(theme::BODY)
        .color(theme::muted())
}

/// A row with its parts pushed to either end.
pub fn spread(key: &str) -> El {
    row()
        .key(key.to_owned())
        .w_full()
        .justify_between()
        .center_y()
        .gap(10.0)
}
