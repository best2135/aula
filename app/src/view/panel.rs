//! Right panel: device status, the effect picker, rune-kit's colour
//! picker, and a note that nothing is sent to a keyboard yet.

use rune::tok::{Theme, motion, radius, type_};
use rune::{El, col, el, row, text};
use rune_kit::ColorPicker;

use crate::state::{Connection, Effect, Event, Studio};

fn status_pill(s: &Studio, t: Theme) -> El {
    let (dot, ink) = match s.connection {
        Connection::NotConnected => (t.text_secondary, t.text_secondary),
        Connection::Connected { .. } => (rune::tok::accent(4, true), t.text),
    };
    row()
        .key("device-status")
        .role("status")
        .label(s.connection.label())
        .h(30.0)
        .px(12.0)
        .center_y()
        .gap(8.0)
        .radius(15.0)
        .fill(t.control_track)
        .child(el().key("status-dot").size(8.0, 8.0).radius(4.0).fill(dot))
        .child(
            text(s.connection.label())
                .key("status-label")
                .font(type_::LABEL)
                .color(ink)
                .a11y_hidden(),
        )
}

fn effect_button(t: Theme, effect: Effect, active: bool) -> El {
    el().key(format!(
        "effect-{}",
        effect.label().to_lowercase().replace(' ', "-")
    ))
    .role("tab")
    .label(effect.label())
    .checked(active)
    .focusable(true)
    .h(32.0)
    .px(10.0)
    .center()
    .radius(radius::MD)
    .fill(if active {
        rune::tok::accent(0, true).alpha(0.22)
    } else {
        t.control_track
    })
    .motion(motion::SNAPPY)
    .on_press(move |s: &mut Studio| {
        s.step(Event::SetEffect(effect));
    })
    .child(
        text(effect.label())
            .key("label")
            .font(type_::LABEL)
            .color(if active { t.text } else { t.text_secondary })
            .a11y_hidden(),
    )
}

pub fn panel(s: &Studio, t: Theme) -> El {
    let kit = rune_kit::Kit::neutral(true);
    let swatches = [
        "#e5484d", "#f76b15", "#ffd60a", "#30a46c", "#0090ff", "#8e4ec6", "#e93d82",
    ]
    .iter()
    .filter_map(|c| rune_kit::Hsv::from_hex(c))
    .collect::<Vec<_>>();

    let picker = ColorPicker::new(s.accent)
        .label("Accent color")
        .size(228.0, 132.0)
        .swatches(swatches)
        .hex_field(&s.accent_hex, |s: &mut Studio| &mut s.accent_hex)
        .on_change(|s: &mut Studio, hsv, _tx| {
            s.step(Event::PickColor(hsv));
        })
        .on_commit(|s: &mut Studio, hsv, _tx| {
            s.step(Event::PickColor(hsv));
        })
        .build(&kit);

    col()
        .key("panel")
        .w(276.0)
        .h_full()
        .px(24.0)
        .pt(20.0)
        .pb(16.0)
        .gap(18.0)
        .fill(t.card)
        .child(status_pill(s, t))
        .child(
            col()
                .key("effect-section")
                .gap(8.0)
                .child(
                    text("Effect")
                        .key("effect-title")
                        .font(type_::SECTION)
                        .color(t.text_secondary),
                )
                .child(
                    row()
                        .key("effects")
                        .w_full()
                        .gap(6.0)
                        .child(effect_button(
                            t,
                            Effect::RainbowWave,
                            s.effect == Effect::RainbowWave,
                        ))
                        .child(effect_button(
                            t,
                            Effect::SolidColor,
                            s.effect == Effect::SolidColor,
                        )),
                ),
        )
        .child(
            col()
                .key("color-section")
                .gap(8.0)
                .child(
                    text("Color")
                        .key("color-title")
                        .font(type_::SECTION)
                        .color(t.text_secondary),
                )
                .child(picker),
        )
        .child(el().key("panel-spacer").grow(1.0))
        .child(
            text("Colors preview here only. Nothing is sent to a keyboard until one is connected.")
                .key("panel-note")
                .w_full()
                .wrap()
                .font(type_::LABEL)
                .color(t.text_secondary.alpha(0.85)),
        )
}
