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
            x: 1.0,
            y: 0.0,
        },
        KeyPos {
            usage: 3,
            x: 8.0,
            y: 0.0,
        },
    ]
}

#[test]
fn pressed_key_warms_and_neighbor_warms_less() {
    let mut fx = HeatmapEffect::default();
    let keys = keys();
    let mut out = [LinearRgb::BLACK; 3];
    fx.render(&keys, 0.0, &mut out);
    fx.event(&Event::KeyDown { usage: 1, t: 0.0 });
    fx.render(&keys, 0.0, &mut out);
    assert!(fx.heat_of(1) > 0.4);
    assert!(fx.heat_of(2) > 0.02 && fx.heat_of(2) < fx.heat_of(1));
    assert!(fx.heat_of(3) < 0.001);
    assert!(out[0].r > out[2].r);
}

#[test]
fn heat_cools_over_time() {
    let mut fx = HeatmapEffect::default();
    let keys = keys();
    let mut out = [LinearRgb::BLACK; 3];
    fx.render(&keys, 0.0, &mut out);
    fx.event(&Event::KeyDown { usage: 1, t: 0.0 });
    fx.render(&keys, 0.0, &mut out);
    let hot = fx.heat_of(1);
    fx.render(&keys, 6.0, &mut out);
    assert!(
        fx.heat_of(1) < hot * 0.4,
        "heat did not cool: {hot} -> {}",
        fx.heat_of(1)
    );
}
