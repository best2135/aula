use aula_proto::Rgb;

use crate::color::LinearRgb;
use crate::color::clamp01;
use crate::color::finite_or;
use crate::effect::Event;
use crate::effect::KeyPos;
use crate::params::ParamDescriptor;
use crate::params::ParamValue;

pub const PARAMS: &[ParamDescriptor] = &[
    ParamDescriptor::color("color_low", "Low color", Rgb::new(30, 230, 200)),
    ParamDescriptor::color("color_high", "Peak color", Rgb::new(255, 70, 160)),
    ParamDescriptor::float("sensitivity", "Sensitivity", 0.1, 4.0, 1.5),
    ParamDescriptor::float("decay", "Decay (per sec)", 0.2, 30.0, 5.0),
    ParamDescriptor::float("base_level", "Background level", 0.0, 0.5, 0.04),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioBarsEffect {
    color_low: LinearRgb,
    color_high: LinearRgb,
    sensitivity: f32,
    decay: f32,
    base_level: f32,
    levels: [f32; 16],
    targets: [f32; 16],
    last_t: Option<f32>,
}

impl Default for AudioBarsEffect {
    fn default() -> AudioBarsEffect {
        AudioBarsEffect {
            color_low: LinearRgb::from_srgb(Rgb::new(30, 230, 200)),
            color_high: LinearRgb::from_srgb(Rgb::new(255, 70, 160)),
            sensitivity: 1.5,
            decay: 5.0,
            base_level: 0.04,
            levels: [0.0; 16],
            targets: [0.0; 16],
            last_t: None,
        }
    }
}

impl AudioBarsEffect {
    pub fn event(&mut self, e: &Event) {
        if let Event::Audio { bands } = *e {
            for (i, b) in bands.iter().enumerate() {
                let target = clamp01(finite_or(*b, 0.0) * finite_or(self.sensitivity, 1.0));
                self.targets[i] = target;
                // Instant attack: peaks register on the frame they
                // arrive; the fall is smoothed in `render`.
                if target > self.levels[i] {
                    self.levels[i] = target;
                }
            }
        }
    }

    pub fn render(&mut self, keys: &[KeyPos], t: f32, out: &mut [LinearRgb]) {
        let t = finite_or(t, 0.0);
        self.release(t);
        if keys.is_empty() {
            return;
        }
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for k in keys {
            let x = finite_or(k.x, 0.0);
            let y = finite_or(k.y, 0.0);
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        let span_x = (max_x - min_x).max(0.0);
        let span_y = (max_y - min_y).max(0.0);
        for (key, px) in keys.iter().zip(out.iter_mut()) {
            let nx = if span_x > 0.0 {
                (finite_or(key.x, 0.0) - min_x) / span_x
            } else {
                0.0
            };
            let ny = if span_y > 0.0 {
                (finite_or(key.y, 0.0) - min_y) / span_y
            } else {
                0.5
            };
            // Column from x; filled from the bottom (largest y).
            let col = ((nx * 15.999).floor() as i32).clamp(0, 15) as usize;
            let level = clamp01(self.levels[col]);
            let from_bottom = 1.0 - clamp01(ny);
            // Soft-edged fill: full below the bar top, off above it,
            // half-lit right at the edge.
            let fill = clamp01((level - from_bottom) * 2.0 + 0.5);
            let base = clamp01(self.base_level);
            let intensity = base + (1.0 - base) * fill * (0.35 + 0.65 * level);
            let color = self.color_low.lerp(self.color_high, level);
            *px = color.scale(clamp01(intensity));
        }
    }

    fn release(&mut self, t: f32) {
        if let Some(prev) = self.last_t {
            let dt = (t - prev).max(0.0);
            if dt > 0.0 {
                let fall = (-self.decay * dt).exp();
                for i in 0..16 {
                    if self.levels[i] > self.targets[i] {
                        self.levels[i] = self.targets[i].max(self.levels[i] * fall);
                    } else {
                        self.levels[i] = self.targets[i];
                    }
                }
            }
        }
        self.last_t = Some(t);
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match name {
            "color_low" => Some(ParamValue::Color(self.color_low.to_srgb(1.0, 2.2))),
            "color_high" => Some(ParamValue::Color(self.color_high.to_srgb(1.0, 2.2))),
            "sensitivity" => Some(ParamValue::Float(self.sensitivity)),
            "decay" => Some(ParamValue::Float(self.decay)),
            "base_level" => Some(ParamValue::Float(self.base_level)),
            _ => None,
        }
    }

    pub fn set_param(&mut self, name: &str, value: ParamValue) -> bool {
        match (name, value) {
            ("color_low", ParamValue::Color(c)) => {
                self.color_low = LinearRgb::from_srgb(c);
                true
            }
            ("color_high", ParamValue::Color(c)) => {
                self.color_high = LinearRgb::from_srgb(c);
                true
            }
            ("sensitivity", ParamValue::Float(v)) => {
                self.sensitivity = PARAMS[2].clamp_float(v);
                true
            }
            ("decay", ParamValue::Float(v)) => {
                self.decay = PARAMS[3].clamp_float(v);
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
