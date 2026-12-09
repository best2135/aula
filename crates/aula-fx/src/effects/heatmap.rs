use aula_proto::Rgb;

use crate::color::LinearRgb;
use crate::color::clamp01;
use crate::color::finite_or;
use crate::effect::Event;
use crate::effect::KeyPos;
use crate::params::ParamDescriptor;
use crate::params::ParamValue;

pub const PARAMS: &[ParamDescriptor] = &[
    ParamDescriptor::color("hot_color", "Hot color", Rgb::new(255, 90, 30)),
    ParamDescriptor::float("heat_per_press", "Heat per press", 0.02, 1.0, 0.8),
    ParamDescriptor::float("cooling", "Cooling (per sec)", 0.0, 3.0, 0.22),
    ParamDescriptor::float("spread", "Neighbor spread", 0.0, 0.9, 0.18),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeatmapEffect {
    hot: LinearRgb,
    heat_per_press: f32,
    cooling: f32,
    spread: f32,
    /// Heat by HID usage (0..=255): fixed size, no allocation.
    heat: [f32; 256],
    last_t: Option<f32>,
    pending_spread: Option<u8>,
}

impl Default for HeatmapEffect {
    fn default() -> HeatmapEffect {
        HeatmapEffect {
            hot: LinearRgb::from_srgb(Rgb::new(255, 90, 30)),
            heat_per_press: 0.8,
            cooling: 0.22,
            spread: 0.18,
            heat: [0.0; 256],
            last_t: None,
            pending_spread: None,
        }
    }
}

impl HeatmapEffect {
    pub fn event(&mut self, e: &Event) {
        if let Event::KeyDown { usage, .. } = *e {
            let i = usize::from(usage);
            self.heat[i] = (self.heat[i] + self.heat_per_press).clamp(0.0, 1.5);
            self.pending_spread = Some(usage);
        }
    }

    pub fn render(&mut self, keys: &[KeyPos], t: f32, out: &mut [LinearRgb]) {
        let t = finite_or(t, 0.0);
        self.cool(t);
        self.apply_spread(keys);
        for (key, px) in keys.iter().zip(out.iter_mut()) {
            let h = self.heat[usize::from(key.usage)];
            *px = heat_color(h, self.hot);
        }
    }

    fn cool(&mut self, t: f32) {
        if let Some(prev) = self.last_t {
            let dt = (t - prev).max(0.0);
            if dt > 0.0 {
                let decay = (-self.cooling * dt).exp();
                for h in &mut self.heat {
                    *h *= decay;
                }
            }
        }
        self.last_t = Some(t);
    }

    fn apply_spread(&mut self, keys: &[KeyPos]) {
        // A press warms its immediate neighbors a little. The hot
        // neighbor usages are found from the layout on this frame;
        // the pressed usage is remembered by `event`.
        let Some(usage) = self.pending_spread.take() else {
            return;
        };
        let Some(origin) = keys.iter().find(|k| k.usage == usage).copied() else {
            return;
        };
        let ox = finite_or(origin.x, 0.0);
        let oy = finite_or(origin.y, 0.0);
        for k in keys {
            if k.usage == usage {
                continue;
            }
            let d2 = (finite_or(k.x, 0.0) - ox).powi(2) + (finite_or(k.y, 0.0) - oy).powi(2);
            if d2 <= 1.01 {
                let i = usize::from(k.usage);
                self.heat[i] = (self.heat[i] + self.heat_per_press * self.spread).clamp(0.0, 1.5);
            }
        }
    }

    pub fn heat_of(&self, usage: u8) -> f32 {
        self.heat[usize::from(usage)]
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match name {
            "hot_color" => Some(ParamValue::Color(self.hot.to_srgb(1.0, 2.2))),
            "heat_per_press" => Some(ParamValue::Float(self.heat_per_press)),
            "cooling" => Some(ParamValue::Float(self.cooling)),
            "spread" => Some(ParamValue::Float(self.spread)),
            _ => None,
        }
    }

    pub fn set_param(&mut self, name: &str, value: ParamValue) -> bool {
        match (name, value) {
            ("hot_color", ParamValue::Color(c)) => {
                self.hot = LinearRgb::from_srgb(c);
                true
            }
            ("heat_per_press", ParamValue::Float(v)) => {
                self.heat_per_press = PARAMS[1].clamp_float(v);
                true
            }
            ("cooling", ParamValue::Float(v)) => {
                self.cooling = PARAMS[2].clamp_float(v);
                true
            }
            ("spread", ParamValue::Float(v)) => {
                self.spread = PARAMS[3].clamp_float(v);
                true
            }
            _ => false,
        }
    }
}

/// Cold-to-hot ramp: deep blue, indigo, red, the hot color, white-hot.
fn heat_color(h: f32, hot: LinearRgb) -> LinearRgb {
    let h = clamp01(finite_or(h, 0.0) / 1.2);
    let cold = LinearRgb::new(0.004, 0.012, 0.07);
    let mid = LinearRgb::new(0.03, 0.015, 0.35);
    let ember = LinearRgb::new(0.6, 0.05, 0.06);
    let white_hot = hot.lerp(LinearRgb::new(1.4, 1.3, 1.1), 0.75);
    if h < 0.3 {
        cold.lerp(mid, h / 0.3)
    } else if h < 0.55 {
        mid.lerp(ember, (h - 0.3) / 0.25)
    } else if h < 0.8 {
        ember.lerp(hot, (h - 0.55) / 0.25)
    } else {
        hot.lerp(white_hot, (h - 0.8) / 0.2)
    }
}

#[cfg(test)]
#[path = "heatmap_tests.rs"]
mod tests;
