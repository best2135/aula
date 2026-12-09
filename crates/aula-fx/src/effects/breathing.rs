use aula_proto::Rgb;

use crate::color::LinearRgb;
use crate::color::clamp01;
use crate::color::finite_or;
use crate::effect::KeyPos;
use crate::params::ParamDescriptor;
use crate::params::ParamValue;

pub const PARAMS: &[ParamDescriptor] = &[
    ParamDescriptor::color("color", "Color", Rgb::new(140, 90, 255)),
    ParamDescriptor::float("speed", "Speed (breaths/sec)", 0.02, 2.0, 0.32),
    ParamDescriptor::float("min_level", "Minimum level", 0.0, 0.9, 0.06),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreathingEffect {
    color: LinearRgb,
    speed: f32,
    min_level: f32,
}

impl Default for BreathingEffect {
    fn default() -> BreathingEffect {
        BreathingEffect {
            color: LinearRgb::from_srgb(Rgb::new(140, 90, 255)),
            speed: 0.32,
            min_level: 0.06,
        }
    }
}

impl BreathingEffect {
    pub fn render(&mut self, _keys: &[KeyPos], t: f32, out: &mut [LinearRgb]) {
        let t = finite_or(t, 0.0);
        // Raised-cosine pulse, smoothed again so the top and bottom
        // of each breath linger instead of looking mechanical.
        let phase = (t * self.speed).fract();
        let phase = if phase < 0.0 { phase + 1.0 } else { phase };
        let raised = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
        let shaped = raised * raised * (3.0 - 2.0 * raised);
        let level = self.min_level + (1.0 - self.min_level) * shaped;
        out.fill(self.color.scale(clamp01(level)));
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match name {
            "color" => Some(ParamValue::Color(self.color.to_srgb(1.0, 2.2))),
            "speed" => Some(ParamValue::Float(self.speed)),
            "min_level" => Some(ParamValue::Float(self.min_level)),
            _ => None,
        }
    }

    pub fn set_param(&mut self, name: &str, value: ParamValue) -> bool {
        match (name, value) {
            ("color", ParamValue::Color(c)) => {
                self.color = LinearRgb::from_srgb(c);
                true
            }
            ("speed", ParamValue::Float(v)) => {
                self.speed = PARAMS[1].clamp_float(v);
                true
            }
            ("min_level", ParamValue::Float(v)) => {
                self.min_level = PARAMS[2].clamp_float(v);
                true
            }
            _ => false,
        }
    }
}
