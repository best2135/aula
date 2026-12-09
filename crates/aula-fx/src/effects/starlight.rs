use aula_proto::Rgb;

use crate::color::LinearRgb;
use crate::color::clamp01;
use crate::color::finite_or;
use crate::effect::KeyPos;
use crate::params::ParamDescriptor;
use crate::params::ParamValue;

pub const PARAMS: &[ParamDescriptor] = &[
    ParamDescriptor::color("color", "Color", Rgb::new(185, 205, 255)),
    ParamDescriptor::int("seed", "Seed", 0, 1_000_000, 42),
    ParamDescriptor::float("density", "Star density", 0.05, 1.0, 0.75),
    ParamDescriptor::float("twinkle_speed", "Twinkle speed", 0.1, 6.0, 1.3),
    ParamDescriptor::float("base_level", "Background level", 0.0, 0.4, 0.05),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarlightEffect {
    color: LinearRgb,
    seed: u32,
    density: f32,
    twinkle_speed: f32,
    base_level: f32,
}

impl Default for StarlightEffect {
    fn default() -> StarlightEffect {
        StarlightEffect {
            color: LinearRgb::from_srgb(Rgb::new(185, 205, 255)),
            seed: 42,
            density: 0.75,
            twinkle_speed: 1.3,
            base_level: 0.05,
        }
    }
}

/// SplitMix-style hash to [0, 1). Pure in its inputs, so a key's
/// twinkle phase depends only on (seed, usage), never on how many
/// frames were rendered before — that is what makes the effect
/// deterministic in tests and stable across layout sizes.
pub(crate) fn hash01(seed: u32, usage: u8, salt: u32) -> f32 {
    let mut z = u64::from(seed)
        ^ (u64::from(usage) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(salt).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

impl StarlightEffect {
    pub fn render(&mut self, keys: &[KeyPos], t: f32, out: &mut [LinearRgb]) {
        let t = finite_or(t, 0.0);
        for (key, px) in keys.iter().zip(out.iter_mut()) {
            let u = key.usage;
            let has_star = hash01(self.seed, u, 1) < clamp01(self.density);
            let base = clamp01(self.base_level);
            let level = if has_star {
                let phase = hash01(self.seed, u, 2);
                let freq = 0.35 + 1.4 * hash01(self.seed, u, 3);
                let s = 0.5
                    + 0.5 * (std::f32::consts::TAU * (t * freq * self.twinkle_speed + phase)).sin();
                // Sharpen the pulse so stars sparkle instead of breathing.
                let pulse = s * s * s;
                base + (1.0 - base) * pulse
            } else {
                base
            };
            *px = self.color.scale(clamp01(level));
        }
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match name {
            "color" => Some(ParamValue::Color(self.color.to_srgb(1.0, 2.2))),
            "seed" => Some(ParamValue::Int(i64::from(self.seed))),
            "density" => Some(ParamValue::Float(self.density)),
            "twinkle_speed" => Some(ParamValue::Float(self.twinkle_speed)),
            "base_level" => Some(ParamValue::Float(self.base_level)),
            _ => None,
        }
    }

    pub fn set_param(&mut self, name: &str, value: ParamValue) -> bool {
        match (name, value) {
            ("color", ParamValue::Color(c)) => {
                self.color = LinearRgb::from_srgb(c);
                true
            }
            ("seed", ParamValue::Int(v)) => {
                self.seed = PARAMS[1].clamp_int(v) as u32;
                true
            }
            ("density", ParamValue::Float(v)) => {
                self.density = PARAMS[2].clamp_float(v);
                true
            }
            ("twinkle_speed", ParamValue::Float(v)) => {
                self.twinkle_speed = PARAMS[3].clamp_float(v);
                true
            }
            ("base_level", ParamValue::Float(v)) => {
                self.base_level = PARAMS[4].clamp_float(v);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
#[path = "starlight_tests.rs"]
mod tests;
