use aula_proto::Rgb;

use crate::color::LinearRgb;
use crate::color::clamp01;
use crate::color::finite_or;
use crate::effect::Event;
use crate::effect::KeyPos;
use crate::params::ParamDescriptor;
use crate::params::ParamValue;

pub const PARAMS: &[ParamDescriptor] = &[
    ParamDescriptor::color("color", "Color", Rgb::new(80, 200, 255)),
    ParamDescriptor::float("speed", "Speed (keys/sec)", 0.5, 30.0, 7.0),
    ParamDescriptor::float("width", "Ring width (keys)", 0.15, 4.0, 0.6),
    ParamDescriptor::float("lifetime", "Lifetime (sec)", 0.3, 6.0, 2.4),
    ParamDescriptor::float("base_level", "Background level", 0.0, 0.6, 0.05),
];

/// Fixed ring capacity: presses beyond this replace the oldest ring.
const MAX_RIPPLES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ring {
    active: bool,
    x: f32,
    y: f32,
    start: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pending {
    active: bool,
    usage: u8,
    t: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleEffect {
    color: LinearRgb,
    speed: f32,
    width: f32,
    lifetime: f32,
    base_level: f32,
    rings: [Ring; MAX_RIPPLES],
    pending: [Pending; 16],
    next_ring: usize,
    next_pending: usize,
}

impl Default for RippleEffect {
    fn default() -> RippleEffect {
        RippleEffect {
            color: LinearRgb::from_srgb(Rgb::new(80, 200, 255)),
            speed: 7.0,
            width: 0.6,
            lifetime: 2.4,
            base_level: 0.05,
            rings: [Ring {
                active: false,
                x: 0.0,
                y: 0.0,
                start: 0.0,
            }; MAX_RIPPLES],
            pending: [Pending {
                active: false,
                usage: 0,
                t: 0.0,
            }; 16],
            next_ring: 0,
            next_pending: 0,
        }
    }
}

impl RippleEffect {
    pub fn event(&mut self, e: &Event) {
        // Positions only arrive with a render, so queue the press by
        // usage and resolve it against the layout on the next frame.
        if let Event::KeyDown { usage, t } = *e {
            self.pending[self.next_pending] = Pending {
                active: true,
                usage,
                t: finite_or(t, 0.0),
            };
            self.next_pending = (self.next_pending + 1) % self.pending.len();
        }
    }

    fn resolve_pending(&mut self, keys: &[KeyPos]) {
        for p in &mut self.pending {
            if !p.active {
                continue;
            }
            p.active = false;
            if let Some(key) = keys.iter().find(|k| k.usage == p.usage) {
                self.rings[self.next_ring] = Ring {
                    active: true,
                    x: finite_or(key.x, 0.0),
                    y: finite_or(key.y, 0.0),
                    start: p.t,
                };
                self.next_ring = (self.next_ring + 1) % MAX_RIPPLES;
            }
        }
    }

    pub fn render(&mut self, keys: &[KeyPos], t: f32, out: &mut [LinearRgb]) {
        let t = finite_or(t, 0.0);
        self.resolve_pending(keys);
        let base = self.color.scale(clamp01(self.base_level));
        let width2 = (finite_or(self.width, 1.0).max(0.05)).powi(2);
        for (key, px) in keys.iter().zip(out.iter_mut()) {
            let kx = finite_or(key.x, 0.0);
            let ky = finite_or(key.y, 0.0);
            let mut c = base;
            for ring in &self.rings {
                if !ring.active {
                    continue;
                }
                let age = t - ring.start;
                if age < 0.0 || age > self.lifetime {
                    continue;
                }
                let dist = ((kx - ring.x).powi(2) + (ky - ring.y).powi(2)).sqrt();
                let radius = age * self.speed;
                let delta = dist - radius;
                let band = (-delta * delta / (2.0 * width2)).exp();
                // Bright flash at the pressed key itself, fading as
                // the ring leaves it behind.
                let flash = (-dist * dist / (2.0 * width2)).exp() * (-age * 6.0).exp();
                let fade = 1.0 - age / self.lifetime;
                let glow = (band + flash) * fade * fade;
                c = c.plus(self.color.scale(clamp01(glow)));
            }
            *px = c;
        }
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match name {
            "color" => Some(ParamValue::Color(self.color.to_srgb(1.0, 2.2))),
            "speed" => Some(ParamValue::Float(self.speed)),
            "width" => Some(ParamValue::Float(self.width)),
            "lifetime" => Some(ParamValue::Float(self.lifetime)),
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
            ("speed", ParamValue::Float(v)) => {
                self.speed = PARAMS[1].clamp_float(v);
                true
            }
            ("width", ParamValue::Float(v)) => {
                self.width = PARAMS[2].clamp_float(v);
                true
            }
            ("lifetime", ParamValue::Float(v)) => {
                self.lifetime = PARAMS[3].clamp_float(v);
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
#[path = "ripple_tests.rs"]
mod tests;
