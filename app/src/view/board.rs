//! The F75 drawn from its real layout, lit by the current frame.
//!
//! A flat top-down board. Keycaps stay dark, as on the real board; each
//! key's LED shows as a glow under the cap and as light through its
//! legend.

use aula_proto::{F75_ANSI, Key, Rgb};
use rune::{Color, El, Shadow, el, oklch, oklcha, text};

use super::theme;
use crate::App;
use crate::state::{Event, Tab};
use aula_proto::{KeyAction, Layer};

/// Space between neighbouring caps, split around each key.
const INSET: f32 = 2.5;
/// Case padding around the key field.
const PAD: f32 = 20.0;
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

/// Two legend sizes only: single characters, and everything else.
fn legend_style(label: &str, u: f32) -> rune::TextStyle {
    let k = (u / 50.0).clamp(0.75, 1.2);
    if label.chars().count() <= 1 {
        rune::TextStyle::new(14.0 * k, 500.0)
    } else {
        rune::TextStyle::new(10.5 * k, 500.0)
    }
}

/// Shorter legends than the layout's names, as printed on real caps.
fn legend(label: &'static str) -> &'static str {
    match label {
        "Left" => "←",
        "Right" => "→",
        "Up" => "↑",
        "Down" => "↓",
        "Caps Lock" => "Caps",
        "Backspace" => "Bksp",
        "Delete" => "Del",
        other => other,
    }
}

/// How bright an LED reads, 0..1, from its sRGB bytes.
fn intensity(c: Rgb) -> f32 {
    f32::from(c.r.max(c.g).max(c.b)) / 255.0
}

/// What a changed key shows on its cap: macros as M1, M2, so a long
/// macro name never spills off the key.
fn cap_legend(app: &App, action: KeyAction) -> String {
    match action {
        KeyAction::Macro {
            buffer_id_minus_one,
            ..
        } => format!("M{}", u16::from(buffer_id_minus_one) + 1),
        other => app.studio.action_label(other),
    }
}

fn keycap(app: &App, u: f32, index: usize, key: &Key, color: Rgb) -> El {
    let studio = &app.studio;
    let keys = &studio.keys;
    // Keys shows every remap; Macros shows the keys that run macros and
    // rings the ones running the selected macro.
    let (editing, marked, selected) = match studio.tab {
        Tab::Keys => (
            true,
            keys.is_remapped(keys.layer, key.led),
            studio.selected_key == Some(index),
        ),
        Tab::Macros => {
            let action = keys.action(Layer::Normal, key.led);
            let bound = matches!(action, KeyAction::Macro { .. });
            let ours = studio.macros.selected.is_some_and(|m| {
                matches!(action, KeyAction::Macro { buffer_id_minus_one, .. }
                    if usize::from(buffer_id_minus_one) == m)
            });
            (true, bound, ours)
        }
        Tab::Device => (true, false, false),
        Tab::Lighting => (false, false, false),
    };
    let w = key.w * u - INSET * 2.0;
    let h = key.h * u - INSET * 2.0;
    let light = theme::led(color);
    // While editing, the lighting steps back so selection and changes read.
    let on = intensity(color) * if editing { 0.25 } else { 1.0 };
    let layer = if studio.tab == Tab::Keys {
        keys.layer
    } else {
        Layer::Normal
    };
    let (label, legend) = if marked {
        (
            cap_legend(app, keys.action(layer, key.led)),
            theme::accent_soft(),
        )
    } else {
        (
            legend(key.label).to_owned(),
            oklch(0.5, 0.008, 270.0).mix(light.mix(Color::WHITE, 0.35), on.powf(0.6)),
        )
    };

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
            if selected { 2.0 } else { 0.0 },
            2.0,
            theme::accent().alpha(if selected { 1.0 } else { 0.0 }),
        )
        .center()
        .on_press(move |app: &mut App| app.send(Event::SelectKey(index)))
        .child(tested_glow(app, index, w, h))
        .child(
            text(label.clone())
                .key("legend")
                .max_w(w - 8.0)
                .truncate()
                .font(legend_style(&label, u))
                .color(device_legend(app, index).unwrap_or(legend))
                .a11y_hidden(),
        )
}

/// The legend over the key test's fills: dark on a held key, light on
/// a tested one so it reads over the orange.
fn device_legend(app: &App, index: usize) -> Option<Color> {
    if held(app, index) {
        Some(theme::ink())
    } else if app.studio.tab == Tab::Device && app.studio.key_test.counts[index] > 0 {
        Some(theme::text())
    } else {
        None
    }
}

fn held(app: &App, index: usize) -> bool {
    app.studio.tab == Tab::Device && app.studio.key_test.down.get(index) == Some(&true)
}

/// On the Device tab, a held key turns white and a tested key warms
/// with how often it was pressed, relative to the most pressed key.
fn tested_glow(app: &App, index: usize, w: f32, h: f32) -> El {
    let t = &app.studio.key_test;
    let count = t.counts.get(index).copied().unwrap_or(0);
    let fill = if app.studio.tab != Tab::Device {
        theme::accent().alpha(0.0)
    } else if held(app, index) {
        theme::text()
    } else if count > 0 {
        let heat = count as f32 / t.most().max(1) as f32;
        theme::accent().alpha(0.14 + 0.36 * heat)
    } else {
        theme::accent().alpha(0.0)
    };
    el().key("tested")
        .absolute(0.0, 0.0)
        .size(w, h)
        .radius(7.0)
        .fill(fill)
}

fn knob(u: f32) -> Option<El> {
    let k = F75_ANSI.knob?;
    let d = k.d * u - INSET * 2.0;
    // Fine knurling: 24 alternating ridges around the rim.
    let ridges: Vec<(f32, Color)> = (0..=24)
        .map(|i| {
            let l = if i % 2 == 0 { 0.24 } else { 0.19 };
            (i as f32 / 24.0, oklch(l, 0.004, 270.0))
        })
        .collect();
    Some(
        el().key("knob")
            .role("img")
            .label("Knob")
            .absolute(PAD + k.x * u + INSET, PAD + k.y * u + INSET)
            .size(d, d)
            .radius(d / 2.0)
            .fill(oklch(0.2, 0.004, 270.0))
            .conic_gradient([0.5, 0.5], 0.0, ridges)
            .border(1.0, oklcha(1.0, 0.0, 0.0, 0.1))
            .shadow(2.0, 6.0, oklcha(0.0, 0.0, 0.0, 0.6))
            .center()
            .child(
                el().key("knob-face")
                    .size(d - 8.0, d - 8.0)
                    .radius((d - 8.0) / 2.0)
                    .fill(oklch(0.17, 0.005, 270.0))
                    .gradient(oklch(0.21, 0.005, 270.0), oklch(0.14, 0.005, 270.0))
                    .child(
                        el().key("knob-mark")
                            .absolute((d - 8.0) / 2.0 - 1.0, 5.0)
                            .size(2.0, 8.0)
                            .radius(1.0)
                            .fill(theme::text().alpha(0.7)),
                    ),
            ),
    )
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

    case
}
