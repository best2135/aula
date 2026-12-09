use aula_proto::Rgb;

use crate::color::LinearRgb;
use crate::effect::KeyPos;
use crate::params::ParamDescriptor;
use crate::params::ParamValue;

pub const PARAMS: &[ParamDescriptor] = &[ParamDescriptor::color(
    "color",
    "Color",
    Rgb::new(98, 176, 255),
)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticEffect {
    color: LinearRgb,
}

impl Default for StaticEffect {
    fn default() -> StaticEffect {
        StaticEffect::new(Rgb::new(98, 176, 255))
    }
}

impl StaticEffect {
    pub fn new(color: Rgb) -> StaticEffect {
        StaticEffect {
            color: LinearRgb::from_srgb(color),
        }
    }

    pub fn color(&self) -> LinearRgb {
        self.color
    }

    pub fn render(&mut self, _keys: &[KeyPos], _t: f32, out: &mut [LinearRgb]) {
        out.fill(self.color);
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match name {
            "color" => Some(ParamValue::Color(self.color.to_srgb(1.0, 2.2))),
            _ => None,
        }
    }

    pub fn set_param(&mut self, name: &str, value: ParamValue) -> bool {
        match (name, value) {
            ("color", ParamValue::Color(c)) => {
                self.color = LinearRgb::from_srgb(c);
                true
            }
            _ => false,
        }
    }
}
