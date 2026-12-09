#![allow(clippy::unwrap_used)]
#![allow(clippy::expect_used)]

use super::*;
use crate::params::ParamValue;
use aula_proto::Rgb;

fn grid(w: u8, h: u8) -> Vec<KeyPos> {
    let mut keys = Vec::new();
    for y in 0..h {
        for x in 0..w {
            keys.push(KeyPos {
                usage: y.wrapping_mul(16).wrapping_add(x).wrapping_add(1),
                x: f32::from(x),
                y: f32::from(y),
            });
        }
    }
    keys
}

#[test]
fn output_length_equals_key_count() {
    let keys = grid(16, 6);
    let mut out = vec![Rgb::new(1, 2, 3); keys.len()];
    for spec in SPECS {
        let mut engine = Engine::new((spec.make)());
        engine.render(&keys, 0.7, &mut out);
        assert_eq!(out.len(), keys.len(), "{}", spec.id);
    }
    // Short output: only leading keys written, no panic.
    let mut short = [Rgb::new(9, 9, 9); 2];
    let mut engine = Engine::default();
    engine.render(&keys, 0.0, &mut short);
    // Long output: tail filled black.
    let mut long = vec![Rgb::new(9, 9, 9); keys.len() + 4];
    engine.render(&keys[..3], 0.0, &mut long);
    assert!(long[3..].iter().all(|c| *c == Rgb::new(0, 0, 0)));
}

#[test]
fn static_gives_exactly_its_color() {
    let keys = grid(4, 2);
    let color = Rgb::new(12, 34, 220);
    let mut engine = Engine::new(Effect::Static(StaticEffect::new(color)));
    let mut out = vec![Rgb::new(0, 0, 0); keys.len()];
    engine.render(&keys, 3.3, &mut out);
    assert!(out.iter().all(|c| *c == color), "{out:?}");
}

#[test]
fn static_roundtrips_every_channel_value() {
    let keys = grid(1, 1);
    let mut out = [Rgb::new(0, 0, 0); 1];
    for v in 0..=255u8 {
        let color = Rgb::new(v, 255 - v, v / 2);
        let mut engine = Engine::new(Effect::Static(StaticEffect::new(color)));
        engine.render(&keys, 0.0, &mut out);
        assert_eq!(out[0], color, "channel {v} did not round-trip");
    }
}

#[test]
fn brightness_zero_is_black() {
    let keys = grid(8, 3);
    for spec in SPECS {
        let mut engine = Engine::new((spec.make)());
        engine.set_brightness(0.0);
        engine.event(&Event::KeyDown { usage: 1, t: 0.0 });
        engine.event(&Event::Audio { bands: [1.0; 16] });
        let mut out = vec![Rgb::new(5, 5, 5); keys.len()];
        engine.render(&keys, 0.5, &mut out);
        assert!(
            out.iter().all(|c| *c == Rgb::new(0, 0, 0)),
            "{} not black at brightness 0",
            spec.id
        );
    }
}

#[test]
fn empty_layout_never_panics_or_nans() {
    let keys: [KeyPos; 0] = [];
    let mut out: [Rgb; 0] = [];
    for spec in SPECS {
        let mut engine = Engine::new((spec.make)());
        engine.event(&Event::KeyDown { usage: 7, t: 0.0 });
        engine.render(&keys, 1.0, &mut out);
    }
    // Single key at odd positions.
    let keys = [KeyPos {
        usage: 200,
        x: -3.5,
        y: 99.0,
    }];
    let mut out = [Rgb::new(1, 1, 1); 1];
    for spec in SPECS {
        let mut engine = Engine::new((spec.make)());
        engine.render(&keys, 0.25, &mut out);
    }
}

#[test]
fn no_effect_produces_nan_for_any_layout_or_time() {
    let weird = [
        KeyPos {
            usage: 0,
            x: f32::NAN,
            y: f32::INFINITY,
        },
        KeyPos {
            usage: 255,
            x: f32::NEG_INFINITY,
            y: f32::NAN,
        },
        KeyPos {
            usage: 42,
            x: 1e30,
            y: -1e30,
        },
    ];
    for spec in SPECS {
        let mut fx = (spec.make)();
        fx.event(&Event::KeyDown {
            usage: 0,
            t: f32::NAN,
        });
        fx.event(&Event::Audio {
            bands: [f32::NAN; 16],
        });
        let mut lin = vec![LinearRgb::BLACK; weird.len()];
        for t in [0.0, f32::NAN, f32::INFINITY, -5.0, 1e20] {
            fx.render(&weird, t, &mut lin);
            for c in &lin {
                assert!(
                    c.r.is_finite() && c.g.is_finite() && c.b.is_finite(),
                    "{} produced non-finite {c:?} at t={t}",
                    spec.id
                );
            }
        }
    }
}

#[test]
fn catalog_lists_nine_effects_with_descriptors() {
    assert_eq!(SPECS.len(), 9);
    let mut engine = Engine::default();
    for spec in SPECS {
        assert!(!spec.params.is_empty(), "{} has no params", spec.id);
        let mut fx = (spec.make)();
        assert_eq!(fx.id(), spec.id);
        for p in spec.params {
            assert_eq!(
                fx.param(p.name),
                Some(p.default),
                "{} param {} default mismatch",
                spec.id,
                p.name
            );
            assert!(fx.set_param(p.name, p.default), "{}.{}", spec.id, p.name);
            assert!(engine.set_param("brightness", ParamValue::Float(0.5)));
        }
    }
    assert!(!engine.set_param("brightness", ParamValue::Bool(true)));
    assert!(!engine.set_param("nope", ParamValue::Float(1.0)));
}

#[test]
fn params_are_clamped_to_descriptor_range() {
    let mut engine = Engine::new(Effect::spectrum_default());
    assert!(engine.set_param("speed", ParamValue::Float(999.0)));
    assert_eq!(engine.param("speed"), Some(ParamValue::Float(1.0)));
    assert!(engine.set_param("speed", ParamValue::Float(-3.0)));
    assert_eq!(engine.param("speed"), Some(ParamValue::Float(0.0)));
    assert!(!engine.set_param("speed", ParamValue::Color(Rgb::new(1, 2, 3))));
}

#[test]
fn audio_bars_light_columns_from_bands() {
    let keys = grid(16, 6);
    let mut engine = Engine::new(Effect::audio_bars_default());
    assert!(engine.set_param("base_level", ParamValue::Float(0.0)));
    let mut out = vec![Rgb::new(0, 0, 0); keys.len()];
    engine.render(&keys, 0.0, &mut out);
    let mut bands = [0.0f32; 16];
    bands[0] = 1.0;
    engine.event(&Event::Audio { bands });
    engine.render(&keys, 0.0, &mut out);
    let lum = |c: &Rgb| u32::from(c.r) + u32::from(c.g) + u32::from(c.b);
    // Bottom-left key (first column, last row) is lit; top of the
    // same column and a silent column stay dark.
    let bottom_left = lum(&out[5 * 16]);
    let top_left = lum(&out[0]);
    let silent = lum(&out[5 * 16 + 8]);
    assert!(bottom_left > 100, "bottom-left dark: {bottom_left}");
    assert!(bottom_left > top_left, "bar has no height");
    assert!(bottom_left > silent + 50, "silent column lit");
}
