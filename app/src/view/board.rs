//! The F75 drawn from its real layout, lit by the current frame.
//!
//! Keycaps stay dark, as on the real board. Each key's LED shows as a glow
//! under the cap and as light through its legend, and the whole frame
//! throws a soft spill of color onto the surface behind the board.

use aula_proto::{F75_ANSI, Key, Rgb};
use rune::{Color, El, Shadow, el, oklch, oklcha, text};

use super::theme;
use crate::App;
use crate::state::Event;

/// Space between neighbouring caps, split around each key.
const INSET: f32 = 2.5;
/// Case padding around the key field.
const PAD: f32 = 20.0;
/// How far the light spill reaches past the case.
const SPILL: f32 = 70.0;
/// Key unit used before the stage has been measured.
pub const DEFAULT_UNIT: f32 = 44.0;

fn board_size(u: f32) -> (f32, f32) {
    (
        F75_ANSI.width * u + PAD * 2.0,
        F75_ANSI.height * u + PAD * 2.0,
    )
}

/// The largest key unit at which the board fits a `[w, h]` area.
pub fn fit_unit(area: [f32; 2]) -> f32 {
    let by_w = (area[0] - PAD * 2.0 - 24.0) / F75_ANSI.width;
    let by_h = (area[1] - PAD * 2.0 - 24.0) / F75_ANSI.height;
    by_w.min(by_h).clamp(30.0, 64.0).floor()
}

fn legend_style(label: &str, w: f32, u: f32) -> rune::TextStyle {
    let k = (u / 50.0).clamp(0.75, 1.2);
    let chars = label.chars().count();
    if chars <= 1 {
        rune::TextStyle::new(13.0 * k, 560.0)
    } else if chars <= 3 || w > 1.6 * u {
        rune::TextStyle::new(10.5 * k, 560.0)
    } else {
        rune::TextStyle::new(9.0 * k, 580.0)
    }
}

/// How bright an LED reads, 0..1, from its sRGB bytes.
fn intensity(c: Rgb) -> f32 {
    f32::from(c.r.max(c.g).max(c.b)) / 255.0
}

fn keycap(app: &App, u: f32, index: usize, key: &Key, color: Rgb) -> El {
    let selected = app.studio.selected_key == Some(index);
    let w = key.w * u - INSET * 2.0;
    let h = key.h * u - INSET * 2.0;
    let light = theme::led(color);
    let on = intensity(color);
    let legend = oklch(0.42, 0.01, 270.0).mix(light.mix(Color::WHITE, 0.35), on.powf(0.6));

    el().key(format!("key-{index}"))
        .role("button")
        .label(key.label)
        .absolute(PAD + key.x * u + INSET, PAD + key.y * u + INSET)
        .size(w, h)
        .radius(7.0)
        .fill(oklch(0.19, 0.006, 270.0))
        .gradient(oklch(0.225, 0.007, 270.0), oklch(0.165, 0.006, 270.0))
        .border(1.0, oklcha(1.0, 0.0, 0.0, 0.055 + 0.08 * on))
        .box_shadow(Shadow {
            y: 0.0,
            blur: 18.0,
            spread: 1.0,
            color: light.alpha(0.62 * on),
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            y: 2.0,
            blur: 3.0,
            color: oklcha(0.0, 0.0, 0.0, 0.55),
            ..Shadow::default()
        })
        .outline(
            if selected { 1.5 } else { 0.0 },
            2.0,
            theme::text().alpha(if selected { 0.85 } else { 0.0 }),
        )
        .center()
        .on_press(move |app: &mut App| app.send(Event::SelectKey(index)))
        .child(
            text(key.label)
                .key("legend")
                .font(legend_style(key.label, w, u))
                .color(legend)
                .a11y_hidden(),
        )
}

fn knob(u: f32) -> Option<El> {
    let k = F75_ANSI.knob?;
    let d = k.d * u - INSET * 2.0;
    let grip = |a: f32| {
        (
            a,
            oklch(0.34 + 0.1 * (a * 12.566).cos().abs(), 0.004, 270.0),
        )
    };
    Some(
        el().key("knob")
            .role("img")
            .label("Knob")
            .absolute(PAD + k.x * u + INSET, PAD + k.y * u + INSET)
            .size(d, d)
            .radius(d / 2.0)
            .fill(oklch(0.3, 0.004, 270.0))
            .conic_gradient(
                [0.5, 0.5],
                0.0,
                [grip(0.0), grip(0.25), grip(0.5), grip(0.75), grip(1.0)],
            )
            .border(1.0, oklcha(1.0, 0.0, 0.0, 0.12))
            .shadow(3.0, 8.0, oklcha(0.0, 0.0, 0.0, 0.6))
            .child(
                el().key("knob-mark")
                    .absolute(d / 2.0 - 1.5, 5.0)
                    .size(3.0, 9.0)
                    .radius(1.5)
                    .fill(theme::text().alpha(0.8)),
            ),
    )
}

/// Three pools of the frame's light on the surface below the board: the
/// left, middle and right thirds, so a wave reads as moving color.
fn spill(colors: &[Rgb], w: f32, h: f32) -> El {
    let third = |lo: f32, hi: f32| -> Vec<Rgb> {
        F75_ANSI
            .keys
            .iter()
            .zip(colors)
            .filter(|(k, _)| {
                let cx = (k.x + k.w / 2.0) / F75_ANSI.width;
                cx >= lo && cx < hi
            })
            .map(|(_, c)| *c)
            .collect()
    };
    let mut layer = el().key("spill").absolute(-SPILL, -SPILL).size(w, h);
    for (i, (lo, hi)) in [(0.0, 0.34), (0.33, 0.67), (0.66, 1.01)]
        .into_iter()
        .enumerate()
    {
        let c = theme::mean(&third(lo, hi));
        let cx = (lo + hi) / 2.0;
        layer = layer.child(
            el().key(format!("pool-{i}"))
                .absolute(0.0, 0.0)
                .size(w, h)
                .radial_gradient(
                    [0.12 + cx * 0.76, 0.54],
                    [w * 0.3, h * 0.46],
                    [
                        (0.0, c.alpha(0.6)),
                        (0.5, c.alpha(0.18)),
                        (1.0, c.alpha(0.0)),
                    ],
                ),
        );
    }
    layer
}

pub fn board(app: &App, u: f32) -> El {
    let (w, h) = board_size(u);
    let colors = &app.studio.colors;

    let mut case = el()
        .key("keyboard")
        .role("group")
        .label("AULA F75")
        .size(w, h)
        .radius(18.0)
        .fill(oklch(0.115, 0.006, 270.0))
        .gradient(oklch(0.165, 0.008, 270.0), oklch(0.1, 0.006, 270.0))
        .border_gradient(
            1.0,
            oklcha(1.0, 0.0, 0.0, 0.14),
            oklcha(1.0, 0.0, 0.0, 0.03),
        )
        .shadow(28.0, 60.0, oklcha(0.0, 0.0, 0.0, 0.7));
    for (i, key) in F75_ANSI.keys.iter().enumerate() {
        let color = colors.get(i).copied().unwrap_or_default();
        case = case.child(keycap(app, u, i, key, color));
    }
    if let Some(k) = knob(u) {
        case = case.child(k);
    }

    // The spill hangs past the board on every side without taking layout room.
    el().key("stage")
        .size(w, h)
        .child(spill(colors, w + SPILL * 2.0, h + SPILL * 2.0))
        .child(case.absolute(0.0, 0.0))
}
