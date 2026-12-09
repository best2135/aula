#![allow(clippy::unwrap_used)]

use super::*;
use crate::color::LinearRgb;

fn grid() -> Vec<KeyPos> {
    (0..24)
        .map(|i| KeyPos {
            usage: (u8::try_from(i).unwrap_or(0)).wrapping_add(1),
            x: (i % 8) as f32,
            y: (i / 8) as f32,
        })
        .collect()
}

#[test]
fn deterministic_for_a_seed() {
    let keys = grid();
    let mut a = StarlightEffect::default();
    let mut b = StarlightEffect::default();
    let mut out_a = vec![LinearRgb::BLACK; keys.len()];
    let mut out_b = vec![LinearRgb::BLACK; keys.len()];
    for t in [0.0, 0.37, 1.9] {
        a.render(&keys, t, &mut out_a);
        b.render(&keys, t, &mut out_b);
        assert_eq!(out_a, out_b, "same seed diverged at t={t}");
    }
}

#[test]
fn different_seed_gives_different_stars() {
    let keys = grid();
    let mut a = StarlightEffect::default();
    let mut b = StarlightEffect::default();
    assert!(b.set_param("seed", ParamValue::Int(7)));
    let mut out_a = vec![LinearRgb::BLACK; keys.len()];
    let mut out_b = vec![LinearRgb::BLACK; keys.len()];
    a.render(&keys, 0.4, &mut out_a);
    b.render(&keys, 0.4, &mut out_b);
    assert_ne!(out_a, out_b);
}

#[test]
fn some_keys_twinkle_brighter_than_background() {
    let keys = grid();
    let mut fx = StarlightEffect::default();
    let mut out = vec![LinearRgb::BLACK; keys.len()];
    fx.render(&keys, 0.8, &mut out);
    let brightest = out.iter().map(|c| c.r + c.g + c.b).fold(0.0f32, f32::max);
    assert!(brightest > 0.5, "no star ever lit up (max={brightest})");
}
