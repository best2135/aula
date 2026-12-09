use crate::color::LinearRgb;
use crate::color::clamp01;
use crate::color::finite_or;
use crate::effect::KeyPos;
use crate::params::ParamDescriptor;
use crate::params::ParamValue;

pub const PARAMS: &[ParamDescriptor] = &[
    ParamDescriptor::float("speed", "Speed (cycles/sec)", 0.0, 1.0, 0.07),
    ParamDescriptor::float("saturation", "Saturation", 0.0, 1.0, 0.9),
    ParamDescriptor::float("value", "Brightness", 0.05, 1.0, 1.0),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpectrumEffect {
    speed: f32,
    saturation: f32,
    value: f32,
}

impl Default for SpectrumEffect {
    fn default() -> SpectrumEffect {
        SpectrumEffect {
            speed: 0.07,
            saturation: 0.9,
            value: 1.0,
        }
    }
}

impl SpectrumEffect {
    pub fn render(&mut self, _keys: &[KeyPos], t: f32, out: &mut [LinearRgb]) {
        let t = finite_or(t, 0.0);
        let c = LinearRgb::from_hsv(
            t * self.speed,
            clamp01(self.saturation),
            clamp01(self.value),
        );
        out.fill(c);
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match name {
            "speed" => Some(ParamValue::Float(self.speed)),
            "saturation" => Some(ParamValue::Float(self.saturation)),
            "value" => Some(ParamValue::Float(self.value)),
            _ => None,
        }
    }

    pub fn set_param(&mut self, name: &str, value: ParamValue) -> bool {
        match (name, value) {
            ("speed", ParamValue::Float(v)) => {
                self.speed = PARAMS[0].clamp_float(v);
                true
            }
            ("saturation", ParamValue::Float(v)) => {
                self.saturation = PARAMS[1].clamp_float(v);
                true
            }
            ("value", ParamValue::Float(v)) => {
                self.value = PARAMS[2].clamp_float(v);
                true
            }
            _ => false,
        }
    }
}
