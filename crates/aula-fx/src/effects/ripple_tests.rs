#![allow(clippy::unwrap_used)]

use super::*;
use crate::color::LinearRgb;

fn keys() -> [KeyPos; 3] {
    [
        KeyPos {
            usage: 1,
            x: 0.0,
            y: 0.0,
        },
        KeyPos {
            usage: 2,
            x: 5.0,
            y: 0.0,
        },
        KeyPos {
            usage: 3,
            x: 10.0,
            y: 0.0,
        },
    ]
}

fn lum(c: LinearRgb) -> f32 {
    c.r + c.g + c.b
}

#[test]
fn pressed_key_lights_first_far_key_later() {
    let mut fx = RippleEffect::default();
    let keys = keys();
    let mut out = [LinearRgb::BLACK; 3];
    fx.render(&keys, 1.0, &mut out);
    fx.event(&Event::KeyDown { usage: 1, t: 1.0 });
    fx.render(&keys, 1.05, &mut out);
    let near_first = lum(out[0]);
    let far_first = lum(out[2]);
    assert!(near_first > far_first + 0.05, "{near_first} vs {far_first}");
    // At 10 keys / 7 keys-per-sec the ring reaches the far key
    // around t = 2.43; sample just after that.
    fx.render(&keys, 2.45, &mut out);
    let far_later = lum(out[2]);
    assert!(
        far_later > far_first + 0.05,
        "far key never lit up: {far_first} -> {far_later}"
    );
}

#[test]
fn unknown_usage_spawns_no_ring_but_does_not_panic() {
    let mut fx = RippleEffect::default();
    let keys = keys();
    let mut out = [LinearRgb::BLACK; 3];
    fx.event(&Event::KeyDown { usage: 99, t: 0.0 });
    fx.render(&keys, 0.1, &mut out);
    assert!(out.iter().all(|c| c.r.is_finite() && c.g.is_finite()));
}
