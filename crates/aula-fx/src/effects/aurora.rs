use crate::color::LinearRgb;
use crate::color::clamp01;
use crate::color::finite_or;
use crate::effect::KeyPos;
use crate::params::ParamDescriptor;
use crate::params::ParamValue;

pub const PARAMS: &[ParamDescriptor] = &[
    ParamDescriptor::float("speed", "Speed", 0.0, 3.0, 0.6),
    ParamDescriptor::float("scale", "Scale (noise/key)", 0.02, 1.2, 0.24),
    ParamDescriptor::float("hue_shift", "Hue shift", 0.0, 1.0, 0.0),
    ParamDescriptor::float("saturation", "Saturation", 0.0, 1.0, 0.85),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AuroraEffect {
    speed: f32,
    scale: f32,
    hue_shift: f32,
    saturation: f32,
}

impl Default for AuroraEffect {
    fn default() -> AuroraEffect {
        AuroraEffect {
            speed: 0.6,
            scale: 0.24,
            hue_shift: 0.0,
            saturation: 0.85,
        }
    }
}

/// Deterministic lattice hash for value noise.
fn lattice(ix: i32, iy: i32, salt: u32) -> f32 {
    let z = (ix as i64).wrapping_mul(0x2545_F491)
        ^ (iy as i64).wrapping_mul(0x9E37_79B1)
        ^ i64::from(salt).wrapping_mul(0x85EB_CA6B);
    // Mix to unsigned bits.
    let mut u = z as u64;
    u = (u ^ (u >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    u = (u ^ (u >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    u ^= u >> 31;
    (u >> 40) as f32 / (1u64 << 24) as f32
}

fn smooth(u: f32) -> f32 {
    let u = clamp01(u);
    u * u * (3.0 - 2.0 * u)
}

fn value_noise(x: f32, y: f32, salt: u32) -> f32 {
    let x = finite_or(x, 0.0);
    let y = finite_or(y, 0.0);
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = smooth(x - ix as f32);
    let fy = smooth(y - iy as f32);
    let a = lattice(ix, iy, salt);
    let b = lattice(ix.wrapping_add(1), iy, salt);
    let c = lattice(ix, iy.wrapping_add(1), salt);
    let d = lattice(ix.wrapping_add(1), iy.wrapping_add(1), salt);
    let top = a + (b - a) * fx;
    let bot = c + (d - c) * fx;
    top + (bot - top) * fy
}

impl AuroraEffect {
    pub fn render(&mut self, keys: &[KeyPos], t: f32, out: &mut [LinearRgb]) {
        let t = finite_or(t, 0.0);
        let sp = finite_or(self.speed, 0.0);
        let sc = finite_or(self.scale, 0.1).max(0.001);
        for (key, px) in keys.iter().zip(out.iter_mut()) {
            let x = finite_or(key.x, 0.0);
            let y = finite_or(key.y, 0.0);
            let n1 = value_noise(x * sc + t * sp * 0.55, y * sc - t * sp * 0.18, 11);
            let n2 = value_noise(
                x * sc * 2.4 - t * sp * 0.4,
                y * sc * 2.4 + t * sp * 0.26,
                23,
            );
            let n = clamp01(n1 * 0.65 + n2 * 0.35);
            // Curtain banding, warped by the noise itself.
            let curtain = 0.72 + 0.28 * (y * 0.9 - t * sp * 1.6 + n * 7.0).sin();
            // Hue sweeps violet -> blue -> teal -> green as n rises.
            let hue = self.hue_shift + 0.78 - n * 0.45;
            let shaped = n.powf(1.35);
            let val = clamp01((0.12 + 0.95 * shaped) * curtain);
            *px = LinearRgb::from_hsv(hue, clamp01(self.saturation), val);
        }
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match name {
            "speed" => Some(ParamValue::Float(self.speed)),
            "scale" => Some(ParamValue::Float(self.scale)),
            "hue_shift" => Some(ParamValue::Float(self.hue_shift)),
            "saturation" => Some(ParamValue::Float(self.saturation)),
            _ => None,
        }
    }

    pub fn set_param(&mut self, name: &str, value: ParamValue) -> bool {
        match (name, value) {
            ("speed", ParamValue::Float(v)) => {
                self.speed = PARAMS[0].clamp_float(v);
                true
            }
            ("scale", ParamValue::Float(v)) => {
                self.scale = PARAMS[1].clamp_float(v);
                true
            }
            ("hue_shift", ParamValue::Float(v)) => {
                self.hue_shift = PARAMS[2].clamp_float(v);
                true
            }
            ("saturation", ParamValue::Float(v)) => {
                self.saturation = PARAMS[3].clamp_float(v);
                true
            }
            _ => false,
        }
    }
}
