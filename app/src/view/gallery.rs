//! The effect gallery under the board: one tile per engine effect.

use std::f32::consts::FRAC_PI_2;

use aula_fx::SPECS;
use rune::{Color, El, col, el, oklch, row, text};

use super::theme;
use crate::App;
use crate::state::Event;

/// Tile art for each effect: a gradient that hints at how it moves.
fn swatch(id: &str) -> Vec<(f32, Color)> {
    let c = |l: f32, ch: f32, h: f32| oklch(l, ch, h);
    match id {
        "static" => vec![(0.0, c(0.62, 0.16, 255.0)), (1.0, c(0.55, 0.15, 255.0))],
        "breathing" => vec![
            (0.0, c(0.22, 0.06, 295.0)),
            (0.5, c(0.6, 0.2, 295.0)),
            (1.0, c(0.22, 0.06, 295.0)),
        ],
        "spectrum" => vec![(0.0, c(0.66, 0.2, 20.0)), (1.0, c(0.66, 0.2, 100.0))],
        "rainbow_wave" => (0..=6)
            .map(|i| (i as f32 / 6.0, c(0.68, 0.19, i as f32 * 60.0)))
            .collect(),
        "ripple" => vec![
            (0.0, c(0.2, 0.05, 230.0)),
            (0.45, c(0.75, 0.15, 220.0)),
            (0.55, c(0.3, 0.08, 230.0)),
            (1.0, c(0.2, 0.05, 230.0)),
        ],
        "heatmap" => vec![
            (0.0, c(0.25, 0.08, 270.0)),
            (0.6, c(0.62, 0.21, 35.0)),
            (1.0, c(0.85, 0.16, 85.0)),
        ],
        "starlight" => vec![
            (0.0, c(0.2, 0.04, 265.0)),
            (0.3, c(0.85, 0.06, 260.0)),
            (0.36, c(0.22, 0.04, 265.0)),
            (0.7, c(0.75, 0.08, 250.0)),
            (0.76, c(0.2, 0.04, 265.0)),
            (1.0, c(0.2, 0.04, 265.0)),
        ],
        "aurora" => vec![
            (0.0, c(0.6, 0.16, 165.0)),
            (0.5, c(0.55, 0.17, 215.0)),
            (1.0, c(0.55, 0.2, 300.0)),
        ],
        "audio_bars" => vec![(0.0, c(0.78, 0.14, 175.0)), (1.0, c(0.65, 0.23, 350.0))],
        _ => vec![(0.0, theme::raised()), (1.0, theme::raised())],
    }
}

fn tile(app: &App, index: usize) -> El {
    let spec = &SPECS[index];
    let active = app.studio.effect_index == index;
    let art = el()
        .key("art")
        .w_full()
        .h(40.0)
        .radius(8.0)
        .fill(theme::raised())
        .linear_gradient(FRAC_PI_2, swatch(spec.id))
        .border(1.0, theme::hairline());
    col()
        .key(format!("effect-{}", spec.id))
        .role("radio")
        .label(spec.name)
        .checked(active)
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .padding(6.0)
        .gap(7.0)
        .radius(12.0)
        .fill(if active {
            theme::raised()
        } else {
            theme::panel()
        })
        .border(
            1.0,
            if active {
                theme::accent().alpha(0.9)
            } else {
                theme::hairline()
            },
        )
        .shadow(
            0.0,
            if active { 18.0 } else { 0.0 },
            theme::accent().alpha(if active { 0.28 } else { 0.0 }),
        )
        .motion(rune::tok::motion::SNAPPY)
        .on_press(move |app: &mut App| app.send(Event::SelectEffect(index)))
        .child(art)
        .child(
            text(short_name(spec.name))
                .key("name")
                .font(theme::SMALL)
                .w_full()
                .truncate_fade()
                .color(if active {
                    theme::text()
                } else {
                    theme::muted()
                })
                .a11y_hidden(),
        )
}

/// The tile caption: the full name when it fits, else its first word.
fn short_name(name: &str) -> &str {
    if name.len() <= 10 {
        name
    } else {
        name.split(' ').next().unwrap_or(name)
    }
}

pub fn gallery(app: &App) -> El {
    let mut tiles = row()
        .key("effects")
        .role("radiogroup")
        .label("Effect")
        .w_full()
        .gap(8.0);
    for i in 0..SPECS.len() {
        tiles = tiles.child(tile(app, i));
    }
    tiles
}
