//! Right panel: the selected effect's parameters, built generically from
//! its descriptors, plus master brightness.

use aula_fx::{ParamDescriptor, ParamKind, ParamValue};
use rune::{El, col, el, row, text};
use rune_kit::{ColorPicker, Kit, Slider, Switch};

use super::theme;
use crate::App;
use crate::state::{Event, rgb_to_hsv};

fn blurb(id: &str) -> &'static str {
    match id {
        "static" => "One steady color across every key.",
        "breathing" => "The whole board fades in and out, slow as breath.",
        "spectrum" => "Every key drifts through the hues together.",
        "rainbow_wave" => "A band of hues sweeps across the board.",
        "ripple" => "Rings of light spread from each key you press.",
        "heatmap" => "Keys warm as you use them and cool when you stop.",
        "starlight" => "Keys twinkle on and off at random, like a night sky.",
        "aurora" => "Slow curtains of color flow over the keys.",
        "audio_bars" => "Columns of light rise with whatever is playing.",
        _ => "",
    }
}

fn label_row(name: &'static str, label: &str, value: String) -> El {
    row()
        .key(format!("{name}-head"))
        .w_full()
        .justify_between()
        .child(
            text(label.to_owned())
                .key("label")
                .font(theme::SMALL)
                .color(theme::muted()),
        )
        .child(
            text(value)
                .key("value")
                .font(theme::SMALL)
                .color(theme::text()),
        )
}

fn float_control(app: &App, k: &Kit, d: &'static ParamDescriptor) -> El {
    let v = match app.studio.param(d.name) {
        Some(ParamValue::Float(v)) => v,
        _ => d.min,
    };
    let name = d.name;
    col()
        .key(format!("param-{name}"))
        .w_full()
        .gap(6.0)
        .child(label_row(name, d.label, format!("{v:.2}")))
        .child(
            Slider::new(format!("slider-{name}"), v)
                .range(d.min..=d.max)
                .label(d.label)
                .hide_label()
                .fill()
                .on_change(move |app: &mut App, v, _| {
                    app.send(Event::SetParam(name, ParamValue::Float(v)))
                })
                .build(k),
        )
}

fn int_control(app: &App, k: &Kit, d: &'static ParamDescriptor) -> El {
    let v = match app.studio.param(d.name) {
        Some(ParamValue::Int(v)) => v,
        _ => d.min as i64,
    };
    let name = d.name;
    col()
        .key(format!("param-{name}"))
        .w_full()
        .gap(6.0)
        .child(label_row(name, d.label, v.to_string()))
        .child(
            Slider::new(format!("slider-{name}"), v as f32)
                .range(d.min..=d.max)
                .step(1.0)
                .label(d.label)
                .hide_label()
                .fill()
                .on_change(move |app: &mut App, v, _| {
                    app.send(Event::SetParam(name, ParamValue::Int(v.round() as i64)))
                })
                .build(k),
        )
}

fn bool_control(app: &App, k: &Kit, d: &'static ParamDescriptor) -> El {
    let on = matches!(app.studio.param(d.name), Some(ParamValue::Bool(true)));
    let name = d.name;
    Switch::new(on)
        .label(d.label)
        .on_toggle(move |app: &mut App| app.send(Event::SetParam(name, ParamValue::Bool(!on))))
        .build(k)
}

/// One chip per color parameter; the chip bound to the picker is ringed.
fn color_chips(app: &App, colors: &[&'static ParamDescriptor]) -> El {
    let mut chips = row().key("color-chips").w_full().gap(8.0);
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
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(15.0)
                .fill(if bound {
                    theme::raised()
                } else {
                    theme::panel()
                })
                .border(
                    1.0,
                    if bound {
                        theme::text().alpha(0.5)
                    } else {
                        theme::hairline()
                    },
                )
                .on_press(move |app: &mut App| app.send(Event::EditColor(name)))
                .child(
                    el().key("dot")
                        .size(14.0, 14.0)
                        .radius(7.0)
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
    chips
}

fn section(key: &str, title: &str) -> El {
    text(title.to_uppercase())
        .key(format!("{key}-title"))
        .font(theme::OVERLINE)
        .color(theme::faint())
}

pub fn inspector(app: &App) -> El {
    let k = Kit::neutral(true);
    let spec = app.studio.spec();
    let colors: Vec<_> = spec
        .params
        .iter()
        .filter(|p| p.kind == ParamKind::Color)
        .collect();

    let mut params = col().key("params").w_full().gap(18.0);
    for d in spec.params {
        params = match d.kind {
            ParamKind::Float => params.child(float_control(app, &k, d)),
            ParamKind::Int => params.child(int_control(app, &k, d)),
            ParamKind::Bool => params.child(bool_control(app, &k, d)),
            ParamKind::Color => params,
        };
    }

    let mut body = col()
        .key("inspector")
        .role("region")
        .label("Effect settings")
        .w(316.0)
        .h_full()
        .px(24.0)
        .pt(26.0)
        .pb(20.0)
        .gap(22.0)
        .fill(theme::panel())
        .border_sides([1.0, 0.0, 0.0, 0.0], theme::hairline())
        .child(
            col()
                .key("effect-head")
                .w_full()
                .gap(6.0)
                .child(
                    text(spec.name)
                        .key("effect-name")
                        .font(theme::DISPLAY)
                        .color(theme::text()),
                )
                .child(
                    text(blurb(spec.id))
                        .key("effect-blurb")
                        .w_full()
                        .wrap()
                        .font(theme::BODY)
                        .color(theme::muted()),
                ),
        )
        .child(
            col()
                .key("master")
                .w_full()
                .gap(6.0)
                .child(label_row(
                    "brightness",
                    "Brightness",
                    format!("{:.0}%", app.studio.brightness * 100.0),
                ))
                .child(
                    Slider::new("slider-brightness", app.studio.brightness)
                        .label("Brightness")
                        .hide_label()
                        .fill()
                        .on_change(|app: &mut App, v, _| app.send(Event::SetBrightness(v)))
                        .build(&k),
                ),
        );

    if !colors.is_empty() {
        let picker = ColorPicker::new(app.studio.picker)
            .label("Color")
            .size(268.0, 120.0)
            .hex_field(&app.studio.picker_hex, |app: &mut App| {
                &mut app.studio.picker_hex
            })
            .on_change(|app: &mut App, hsv, _| app.send(Event::PickColor(hsv)))
            .on_commit(|app: &mut App, hsv, _| app.send(Event::PickColor(hsv)))
            .build(&k);
        let mut color_block = col()
            .key("colors")
            .w_full()
            .gap(10.0)
            .child(section("colors", "Color"));
        if colors.len() > 1 {
            color_block = color_block.child(color_chips(app, &colors));
        }
        body = body.child(color_block.child(picker));
    }

    if spec.params.iter().any(|p| p.kind != ParamKind::Color) {
        body = body.child(
            col()
                .key("motion")
                .w_full()
                .gap(14.0)
                .child(section("motion", "Motion"))
                .child(params),
        );
    }
    body
}
