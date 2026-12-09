use crate::color::LinearRgb;
use crate::color::clamp01;
use crate::color::finite_or;
use crate::effect::KeyPos;
use crate::params::ParamDescriptor;
use crate::params::ParamValue;

pub const PARAMS: &[ParamDescriptor] = &[
    ParamDescriptor::float("speed", "Speed (cycles/sec)", 0.0, 2.0, 0.22),
    ParamDescriptor::float("scale", "Scale (cycles/key)", 0.01, 3.0, 0.14),
    ParamDescriptor::float("angle", "Angle (degrees)", 0.0, 360.0, 35.0),
    ParamDescriptor::float("saturation", "Saturation", 0.0, 1.0, 0.9),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RainbowWaveEffect {
    speed: f32,
    scale: f32,
    angle_deg: f32,
    saturation: f32,
}

impl Default for RainbowWaveEffect {
    fn default() -> RainbowWaveEffect {
        RainbowWaveEffect {
            speed: 0.22,
            scale: 0.14,
            angle_deg: 35.0,
            saturation: 0.9,
        }
    }
}

impl RainbowWaveEffect {
    pub fn render(&mut self, keys: &[KeyPos], t: f32, out: &mut [LinearRgb]) {
        let t = finite_or(t, 0.0);
        let rad = finite_or(self.angle_deg, 0.0).to_radians();
        let (sin, cos) = rad.sin_cos();
        for (key, px) in keys.iter().zip(out.iter_mut()) {
            let proj = finite_or(key.x, 0.0) * cos + finite_or(key.y, 0.0) * sin;
            let hue = t * self.speed + proj * self.scale;
            *px = LinearRgb::from_hsv(hue, clamp01(self.saturation), 1.0);
        }
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match name {
            "speed" => Some(ParamValue::Float(self.speed)),
            "scale" => Some(ParamValue::Float(self.scale)),
            "angle" => Some(ParamValue::Float(self.angle_deg)),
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
            ("angle", ParamValue::Float(v)) => {
                self.angle_deg = PARAMS[2].clamp_float(v);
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
