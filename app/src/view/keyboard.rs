//! The stylized placeholder 75% keyboard: rounded keycaps whose colours come
//! from the selected effect. This layout is stand-in art, not F75 data — the
//! real key positions will replace the table below.

use rune::tok::{Theme, type_};
use rune::{Color, El, col, el, oklch, row, text};

use crate::state::{Effect, Event, Studio};

const UNIT: f32 = 36.0;
const KEY_H: f32 = 50.0;
const GAP: f32 = 6.0;

/// Placeholder rows above the bottom row: `(label, width in units)`.
/// Every row totals 16 units, as does the bottom row built separately.
const ROWS: [&[(&str, f32)]; 5] = [
    &[
        ("Esc", 1.0),
        ("F1", 1.0),
        ("F2", 1.0),
        ("F3", 1.0),
        ("F4", 1.0),
        ("F5", 1.0),
        ("F6", 1.0),
        ("F7", 1.0),
        ("F8", 1.0),
        ("F9", 1.0),
        ("F10", 1.0),
        ("F11", 1.0),
        ("F12", 1.0),
        ("Ins", 1.0),
        ("Del", 1.0),
        ("Home", 1.0),
    ],
    &[
        ("`", 1.0),
        ("1", 1.0),
        ("2", 1.0),
        ("3", 1.0),
        ("4", 1.0),
        ("5", 1.0),
        ("6", 1.0),
        ("7", 1.0),
        ("8", 1.0),
        ("9", 1.0),
        ("0", 1.0),
        ("-", 1.0),
        ("=", 1.0),
        ("Bksp", 2.0),
        ("PgUp", 1.0),
    ],
    &[
        ("Tab", 1.5),
        ("Q", 1.0),
        ("W", 1.0),
        ("E", 1.0),
        ("R", 1.0),
        ("T", 1.0),
        ("Y", 1.0),
        ("U", 1.0),
        ("I", 1.0),
        ("O", 1.0),
        ("P", 1.0),
        ("[", 1.0),
        ("]", 1.0),
        ("\\", 1.5),
        ("PgDn", 1.0),
    ],
    &[
        ("Caps", 1.75),
        ("A", 1.0),
        ("S", 1.0),
        ("D", 1.0),
        ("F", 1.0),
        ("G", 1.0),
        ("H", 1.0),
        ("J", 1.0),
        ("K", 1.0),
        ("L", 1.0),
        (";", 1.0),
        ("'", 1.0),
        ("Enter", 2.25),
        ("Del", 1.0),
    ],
    &[
        ("Shift", 2.0),
        ("Z", 1.0),
        ("X", 1.0),
        ("C", 1.0),
        ("V", 1.0),
        ("B", 1.0),
        ("N", 1.0),
        ("M", 1.0),
        (",", 1.0),
        (".", 1.0),
        ("/", 1.0),
        ("Shift", 2.0),
        ("↑", 1.0),
        ("End", 1.0),
    ],
];

fn wave_color(phase: f32, x_units: f32, y: usize) -> Color {
    let hue = (phase * 110.0 + x_units * 17.0 + y as f32 * 34.0).rem_euclid(360.0);
    oklch(0.64, 0.19, hue)
}

fn key_color(s: &Studio, x_units: f32, row: usize) -> Color {
    match s.effect {
        Effect::RainbowWave => wave_color(s.phase, x_units, row),
        Effect::SolidColor => s.accent.to_color(),
    }
}

/// Long labels on one-unit keys (Home, Bksp, PgUp…) step down a size so
/// they sit inside the cap instead of kissing its corners.
fn cap_style(label: &str, width: f32) -> rune::TextStyle {
    if width < 52.0 && label.chars().count() > 3 {
        rune::TextStyle::new(10.5, 500.0)
    } else {
        type_::LABEL
    }
}

fn keycap(s: &Studio, t: Theme, row_idx: usize, idx: usize, label: &str, units: f32, x: f32) -> El {
    let selected = s.selected_key == Some((row_idx, idx));
    let ink: Color = Color::WHITE;
    // Width: units of key plus the gaps they span.
    let w = units * UNIT + (units - 1.0).max(0.0) * GAP;
    el().key(format!("key-{row_idx}-{idx}"))
        .role("button")
        .label(label)
        .size(w, KEY_H)
        .radius(9.0)
        .fill(key_color(s, x, row_idx))
        .border(
            if selected { 2.5 } else { 1.0 },
            if selected {
                Color::WHITE
            } else {
                t.edge.alpha(0.35)
            },
        )
        .center()
        .motion(rune::tok::motion::SNAPPY)
        .on_press(move |s: &mut Studio| {
            s.step(Event::PressKey(row_idx, idx));
        })
        .child(
            text(label)
                .key("cap-label")
                .font(cap_style(label, w))
                .color(ink)
                .a11y_hidden(),
        )
}

fn board_row(s: &Studio, t: Theme, row_idx: usize, keys: &[(&str, f32)]) -> El {
    let mut line = row().key(format!("keys-row-{row_idx}")).gap(GAP);
    let mut x = 0.0f32;
    for (idx, (label, units)) in keys.iter().enumerate() {
        line = line.child(keycap(s, t, row_idx, idx, label, *units, x));
        x += units;
    }
    line
}

fn bottom_row(s: &Studio, t: Theme) -> El {
    // 1.25*3 + 6.25 + 1*6 = 16 units.
    let keys: [(&str, f32); 10] = [
        ("Ctrl", 1.25),
        ("Win", 1.25),
        ("Alt", 1.25),
        ("Space", 6.25),
        ("Alt", 1.0),
        ("Fn", 1.0),
        ("Ctrl", 1.0),
        ("←", 1.0),
        ("↓", 1.0),
        ("→", 1.0),
    ];
    board_row(s, t, 5, &keys)
}

pub fn keyboard(s: &Studio, t: Theme) -> El {
    let mut board = col().key("keyboard").gap(GAP);
    for (row_idx, keys) in ROWS.iter().enumerate() {
        board = board.child(board_row(s, t, row_idx, keys));
    }
    board = board.child(bottom_row(s, t));

    col()
        .key("keyboard-card")
        .w_full()
        .padding(18.0)
        .gap(14.0)
        .radius(16.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(
            row()
                .key("keyboard-head")
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    col()
                        .key("keyboard-title")
                        .gap(1.0)
                        .child(
                            text("AULA F75")
                                .key("model")
                                .font(type_::SECTION)
                                .color(t.text),
                        )
                        .child(
                            text("75% · placeholder layout")
                                .key("layout-note")
                                .font(type_::LABEL)
                                .color(t.text_secondary),
                        ),
                )
                .child(
                    el().key("knob")
                        .size(34.0, 34.0)
                        .radius(17.0)
                        .fill(t.control_track)
                        .border(1.0, t.card_border)
                        .child(
                            el().key("knob-mark")
                                .absolute(15.0, 3.0)
                                .size(4.0, 10.0)
                                .radius(2.0)
                                .fill(t.text),
                        ),
                ),
        )
        .child(board)
}
