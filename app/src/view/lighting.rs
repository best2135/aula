//! The Lighting panel: pick an effect, set brightness, then tune the
//! effect's own parameters, built generically from its descriptors.

use std::f32::consts::FRAC_PI_2;

use aula_fx::{ParamDescriptor, ParamKind, ParamValue, SPECS};
use rune::{Color, El, GridTrack, col, el, oklch, row, text};
use rune_kit::{ColorPicker, Kit, Slider, Switch};

use super::{theme, ui};
use crate::App;
use crate::state::{Event, rgb_to_hsv};

fn blurb(id: &str) -> &'static str {
    match id {
        "static" => "One steady color on every key.",
        "breathing" => "The board fades in and out.",
        "spectrum" => "Every key drifts through the hues together.",
        "rainbow_wave" => "A band of hues sweeps across the board.",
        "ripple" => "Rings spread from each key you press.",
        "heatmap" => "Keys warm as you use them.",
        "starlight" => "Keys twinkle on and off at random.",
        "aurora" => "Slow curtains of color flow over the keys.",
        "audio_bars" => "Columns rise with whatever is playing.",
        _ => "",
    }
}

/// A strip hinting at how each effect moves.
fn swatch(id: &str) -> Vec<(f32, Color)> {
    let c = oklch;
    match id {
        "static" => vec![(0.0, c(0.62, 0.16, 255.0)), (1.0, c(0.58, 0.15, 255.0))],
        "breathing" => vec![
            (0.0, c(0.2, 0.05, 295.0)),
            (0.5, c(0.6, 0.2, 295.0)),
            (1.0, c(0.2, 0.05, 295.0)),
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
            (0.0, c(0.18, 0.03, 265.0)),
            (0.3, c(0.85, 0.06, 260.0)),
            (0.36, c(0.2, 0.03, 265.0)),
            (0.7, c(0.75, 0.08, 250.0)),
            (0.76, c(0.18, 0.03, 265.0)),
            (1.0, c(0.18, 0.03, 265.0)),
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

fn effect_tile(app: &App, index: usize) -> El {
    let spec = &SPECS[index];
    let on = app.studio.effect_index == index;
    col()
        .key(format!("effect-{}", spec.id))
        .role("radio")
        .label(spec.name)
        .checked(on)
        .focusable(true)
        .min_w(0.0)
        .padding(8.0)
        .gap(8.0)
        .radius(8.0)
        .fill(if on { theme::raised() } else { theme::field() })
        .border(1.0, if on { theme::text() } else { theme::line() })
        .hover(theme::hover())
        .on_press(move |app: &mut App| app.send(Event::SelectEffect(index)))
        .child(
            el().key("art")
                .w_full()
                .h(18.0)
                .radius(3.0)
                .fill(theme::raised())
                .linear_gradient(FRAC_PI_2, swatch(spec.id)),
        )
        .child(
            text(spec.name)
                .key("name")
                .w_full()
                .truncate()
                .font(theme::SMALL)
                .color(if on { theme::text() } else { theme::muted() })
                .a11y_hidden(),
        )
}

fn effects(app: &App) -> El {
    let mut grid = el()
        .key("effects")
        .role("radiogroup")
        .label("Effect")
        .w_full()
        .grid_columns(&[GridTrack::fr(1.0), GridTrack::fr(1.0), GridTrack::fr(1.0)])
        .gap(6.0);
    for i in 0..SPECS.len() {
        grid = grid.child(effect_tile(app, i));
    }
    ui::section("effect-list", "Effect").child(grid)
}

const METER_STEPS: usize = 16;

/// Brightness as a row of steps: click a step to set it.
fn brightness(app: &App) -> El {
    let v = app.studio.brightness;
    let lit = (v * METER_STEPS as f32).round() as usize;
    let mut bars = row()
        .key("meter")
        .role("group")
        .label("Brightness")
        .h(22.0)
        .gap(3.0);
    for i in 0..METER_STEPS {
        let level = (i + 1) as f32 / METER_STEPS as f32;
        bars = bars.child(
            el().key(format!("step-{i}"))
                .role("button")
                .label(format!("{:.0}%", level * 100.0))
                .focusable(true)
                .w(14.0)
                .h_full()
                .radius(3.0)
                .fill(if i < lit {
                    theme::text()
                } else {
                    theme::text().alpha(0.1)
                })
                .hover(theme::text().alpha(0.2))
                .on_press(move |app: &mut App| app.send(Event::SetBrightness(level))),
        );
    }
    ui::section("brightness", "Brightness").child(
        ui::spread("brightness-row").child(bars).child(
            text(format!("{:.0}%", v * 100.0))
                .key("value")
                .font(theme::SMALL)
                .color(theme::text()),
        ),
    )
}

fn param_head(name: &'static str, label: &str, value: String) -> El {
    ui::spread(&format!("{name}-head"))
        .child(
            text(label.to_owned())
                .key("label")
                .font(theme::LABEL)
                .color(theme::soft()),
        )
        .child(
            text(value)
                .key("value")
                .font(theme::SMALL)
                .color(theme::muted()),
        )
}

fn slider_param(app: &App, k: &Kit, d: &'static ParamDescriptor) -> El {
    let name = d.name;
    let (v, shown, int) = match app.studio.param(name) {
        Some(ParamValue::Int(v)) => (v as f32, v.to_string(), true),
        Some(ParamValue::Float(v)) => (v, format!("{v:.2}"), false),
        _ => (d.min, String::new(), false),
    };
    let mut slider = Slider::new(format!("slider-{name}"), v)
        .range(d.min..=d.max)
        .label(d.label)
        .hide_label()
        .fill();
    if int {
        slider = slider.step(1.0).on_change(move |app: &mut App, v, _| {
            app.send(Event::SetParam(name, ParamValue::Int(v.round() as i64)))
        });
    } else {
        slider = slider.on_change(move |app: &mut App, v, _| {
            app.send(Event::SetParam(name, ParamValue::Float(v)))
        });
    }
    col()
        .key(format!("param-{name}"))
        .w_full()
        .gap(6.0)
        .child(param_head(name, d.label, shown))
        .child(slider.build(k))
}

fn bool_param(app: &App, k: &Kit, d: &'static ParamDescriptor) -> El {
    let on = matches!(app.studio.param(d.name), Some(ParamValue::Bool(true)));
    let name = d.name;
    Switch::new(on)
        .label(d.label)
        .on_toggle(move |app: &mut App| app.send(Event::SetParam(name, ParamValue::Bool(!on))))
        .build(k)
}

fn color_section(app: &App, k: &Kit, colors: &[&'static ParamDescriptor]) -> El {
    let mut block = ui::section("colors", "Color");
    if colors.len() > 1 {
        let mut chips = row().key("color-chips").w_full().gap(6.0);
        for d in colors {
            let name = d.name;
            let c = match app.studio.param(name) {
                Some(ParamValue::Color(c)) => c,
                _ => aula_proto::Rgb::default(),
            };
            let bound = app.studio.color_param == Some(name);
            chips = chips.child(
                row()
                    .key(format!("chip-{name}"))
                    .role("radio")
                    .label(d.label)
                    .checked(bound)
                    .focusable(true)
                    .h(30.0)
                    .px(10.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .border(1.0, if bound { theme::text() } else { theme::edge() })
                    .hover(theme::hover())
                    .on_press(move |app: &mut App| app.send(Event::EditColor(name)))
                    .child(
                        el().key("swatch")
                            .size(12.0, 12.0)
                            .radius(3.0)
                            .fill(rgb_to_hsv(c).to_color()),
                    )
                    .child(
                        text(d.label)
                            .key("chip-label")
                            .font(theme::SMALL)
                            .color(theme::text()),
                    ),
            );
        }
        block = block.child(chips);
    }
    block.child(
        ColorPicker::new(app.studio.picker)
            .label("Color")
            .size(340.0, 120.0)
            .hex_field(&app.studio.picker_hex, |app: &mut App| {
                &mut app.studio.picker_hex
            })
            .on_change(|app: &mut App, hsv, _| app.send(Event::PickColor(hsv)))
            .on_commit(|app: &mut App, hsv, _| app.send(Event::PickColor(hsv)))
            .build(k),
    )
}

fn hero(app: &App) -> El {
    let spec = app.studio.spec();
    col()
        .key("hero")
        .w_full()
        .px(20.0)
        .pt(20.0)
        .pb(18.0)
        .gap(6.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::line())
        .child(
            text(spec.name)
                .key("effect-name")
                .font(theme::TITLE)
                .color(theme::text()),
        )
        .child(ui::note("effect-blurb", blurb(spec.id)))
}

pub fn panel(app: &App) -> El {
    let k = theme::kit();
    let spec = app.studio.spec();
    let colors: Vec<_> = spec
        .params
        .iter()
        .filter(|p| p.kind == ParamKind::Color)
        .collect();

    let mut body = col()
        .key("lighting")
        .w_full()
        .child(hero(app))
        .child(effects(app))
        .child(brightness(app));
    if !colors.is_empty() {
        body = body.child(color_section(app, &k, &colors));
    }
    let tunables: Vec<_> = spec
        .params
        .iter()
        .filter(|p| p.kind != ParamKind::Color)
        .collect();
    if !tunables.is_empty() {
        let mut motion = ui::section("motion", "Motion");
        for d in tunables {
            motion = motion.child(match d.kind {
                ParamKind::Bool => bool_param(app, &k, d),
                _ => slider_param(app, &k, d),
            });
        }
        body = body.child(motion);
    }
    body
}
