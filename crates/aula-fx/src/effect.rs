use aula_proto::Rgb;

use crate::color::LinearRgb;
use crate::color::clamp01;
use crate::color::finite_or;
use crate::effects::AudioBarsEffect;
use crate::effects::AuroraEffect;
use crate::effects::BreathingEffect;
use crate::effects::HeatmapEffect;
use crate::effects::RainbowWaveEffect;
use crate::effects::RippleEffect;
use crate::effects::SpectrumEffect;
use crate::effects::StarlightEffect;
use crate::effects::StaticEffect;
use crate::params::ParamDescriptor;
use crate::params::ParamValue;

/// One key on the keyboard: its HID usage ID and its position in
/// key units (1.0 = one key pitch), origin wherever the layout
/// puts it. The engine never assumes a particular layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyPos {
    pub usage: u8,
    pub x: f32,
    pub y: f32,
}

/// Input that reactive effects respond to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    KeyDown { usage: u8, t: f32 },
    Audio { bands: [f32; 16] },
}

/// A closed set of effects with per-effect parameters.
///
/// `Effect` is an enum rather than a trait because a closed enum lets
/// the UI enumerate every effect and edit its parameters generically
/// from descriptors, with no trait objects or downcasting.
/// Large stateful variants are boxed once at construction so the
/// enum stays small on the stack; this allocates at setup only.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Static(StaticEffect),
    Breathing(BreathingEffect),
    Spectrum(SpectrumEffect),
    RainbowWave(RainbowWaveEffect),
    Ripple(Box<RippleEffect>),
    Heatmap(Box<HeatmapEffect>),
    Starlight(StarlightEffect),
    Aurora(AuroraEffect),
    AudioBars(AudioBarsEffect),
}

/// Catalog entry: identity, parameter descriptors and a constructor,
/// so a UI can list effects and instantiate any of them generically.
#[derive(Clone, Copy, Debug)]
pub struct EffectSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub params: &'static [ParamDescriptor],
    pub make: fn() -> Effect,
}

pub const SPECS: &[EffectSpec] = &[
    EffectSpec {
        id: "static",
        name: "Static",
        params: crate::effects::STATIC_PARAMS,
        make: Effect::static_default,
    },
    EffectSpec {
        id: "breathing",
        name: "Breathing",
        params: crate::effects::BREATHING_PARAMS,
        make: Effect::breathing_default,
    },
    EffectSpec {
        id: "spectrum",
        name: "Spectrum cycle",
        params: crate::effects::SPECTRUM_PARAMS,
        make: Effect::spectrum_default,
    },
    EffectSpec {
        id: "rainbow_wave",
        name: "Rainbow wave",
        params: crate::effects::RAINBOW_WAVE_PARAMS,
        make: Effect::rainbow_wave_default,
    },
    EffectSpec {
        id: "ripple",
        name: "Ripple",
        params: crate::effects::RIPPLE_PARAMS,
        make: Effect::ripple_default,
    },
    EffectSpec {
        id: "heatmap",
        name: "Heatmap",
        params: crate::effects::HEATMAP_PARAMS,
        make: Effect::heatmap_default,
    },
    EffectSpec {
        id: "starlight",
        name: "Starlight",
        params: crate::effects::STARLIGHT_PARAMS,
        make: Effect::starlight_default,
    },
    EffectSpec {
        id: "aurora",
        name: "Aurora",
        params: crate::effects::AURORA_PARAMS,
        make: Effect::aurora_default,
    },
    EffectSpec {
        id: "audio_bars",
        name: "Audio bars",
        params: crate::effects::AUDIO_BARS_PARAMS,
        make: Effect::audio_bars_default,
    },
];

impl Default for Effect {
    fn default() -> Effect {
        Effect::Static(StaticEffect::default())
    }
}

impl Effect {
    pub fn static_default() -> Effect {
        Effect::Static(StaticEffect::default())
    }

    pub fn breathing_default() -> Effect {
        Effect::Breathing(BreathingEffect::default())
    }

    pub fn spectrum_default() -> Effect {
        Effect::Spectrum(SpectrumEffect::default())
    }

    pub fn rainbow_wave_default() -> Effect {
        Effect::RainbowWave(RainbowWaveEffect::default())
    }

    pub fn ripple_default() -> Effect {
        Effect::Ripple(Box::<RippleEffect>::default())
    }

    pub fn heatmap_default() -> Effect {
        Effect::Heatmap(Box::<HeatmapEffect>::default())
    }

    pub fn starlight_default() -> Effect {
        Effect::Starlight(StarlightEffect::default())
    }

    pub fn aurora_default() -> Effect {
        Effect::Aurora(AuroraEffect::default())
    }

    pub fn audio_bars_default() -> Effect {
        Effect::AudioBars(AudioBarsEffect::default())
    }

    /// Look up a catalog entry by id.
    pub fn spec(id: &str) -> Option<&'static EffectSpec> {
        SPECS.iter().find(|s| s.id == id)
    }

    /// Instantiate a catalog effect by id with its default parameters.
    pub fn by_id(id: &str) -> Option<Effect> {
        Effect::spec(id).map(|s| (s.make)())
    }

    pub fn id(&self) -> &'static str {
        match self {
            Effect::Static(_) => "static",
            Effect::Breathing(_) => "breathing",
            Effect::Spectrum(_) => "spectrum",
            Effect::RainbowWave(_) => "rainbow_wave",
            Effect::Ripple(_) => "ripple",
            Effect::Heatmap(_) => "heatmap",
            Effect::Starlight(_) => "starlight",
            Effect::Aurora(_) => "aurora",
            Effect::AudioBars(_) => "audio_bars",
        }
    }

    pub fn spec_of(&self) -> &'static EffectSpec {
        Effect::spec(self.id()).unwrap_or(&SPECS[0])
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match self {
            Effect::Static(e) => e.param(name),
            Effect::Breathing(e) => e.param(name),
            Effect::Spectrum(e) => e.param(name),
            Effect::RainbowWave(e) => e.param(name),
            Effect::Ripple(e) => e.param(name),
            Effect::Heatmap(e) => e.param(name),
            Effect::Starlight(e) => e.param(name),
            Effect::Aurora(e) => e.param(name),
            Effect::AudioBars(e) => e.param(name),
        }
    }

    /// Set a parameter by name, clamped to its descriptor range.
    /// Returns false for an unknown name or a value of the wrong kind.
    pub fn set_param(&mut self, name: &str, value: ParamValue) -> bool {
        match self {
            Effect::Static(e) => e.set_param(name, value),
            Effect::Breathing(e) => e.set_param(name, value),
            Effect::Spectrum(e) => e.set_param(name, value),
            Effect::RainbowWave(e) => e.set_param(name, value),
            Effect::Ripple(e) => e.set_param(name, value),
            Effect::Heatmap(e) => e.set_param(name, value),
            Effect::Starlight(e) => e.set_param(name, value),
            Effect::Aurora(e) => e.set_param(name, value),
            Effect::AudioBars(e) => e.set_param(name, value),
        }
    }

    pub fn event(&mut self, e: &Event) {
        match self {
            Effect::Ripple(fx) => fx.event(e),
            Effect::Heatmap(fx) => fx.event(e),
            Effect::AudioBars(fx) => fx.event(e),
            _ => {}
        }
    }

    /// Render into linear-light colors, one per key, same order.
    /// Entries in `out` beyond `keys.len()` are filled black.
    pub fn render(&mut self, keys: &[KeyPos], t: f32, out: &mut [LinearRgb]) {
        let n = keys.len().min(out.len());
        match self {
            Effect::Static(fx) => fx.render(&keys[..n], t, &mut out[..n]),
            Effect::Breathing(fx) => fx.render(&keys[..n], t, &mut out[..n]),
            Effect::Spectrum(fx) => fx.render(&keys[..n], t, &mut out[..n]),
            Effect::RainbowWave(fx) => fx.render(&keys[..n], t, &mut out[..n]),
            Effect::Ripple(fx) => fx.render(&keys[..n], t, &mut out[..n]),
            Effect::Heatmap(fx) => fx.render(&keys[..n], t, &mut out[..n]),
            Effect::Starlight(fx) => fx.render(&keys[..n], t, &mut out[..n]),
            Effect::Aurora(fx) => fx.render(&keys[..n], t, &mut out[..n]),
            Effect::AudioBars(fx) => fx.render(&keys[..n], t, &mut out[..n]),
        }
        out[n..].fill(LinearRgb::BLACK);
    }
}

/// Master (engine-wide) parameters, applied after every effect.
pub const MASTER_PARAMS: &[ParamDescriptor] = &[
    ParamDescriptor::float("brightness", "Brightness", 0.0, 1.0, 1.0),
    ParamDescriptor::float("gamma", "Gamma", 1.0, 3.0, 2.2),
];

/// An effect plus master brightness/gamma, rendering `aula_proto::Rgb`
/// frames. The linear scratch buffer is reused between frames and
/// only grows when a larger layout than before is rendered, so steady
/// frames do not allocate.
#[derive(Clone, Debug)]
pub struct Engine {
    effect: Effect,
    brightness: f32,
    gamma: f32,
    scratch: Vec<LinearRgb>,
}

impl Default for Engine {
    fn default() -> Engine {
        Engine::new(Effect::static_default())
    }
}

impl Engine {
    pub fn new(effect: Effect) -> Engine {
        Engine {
            effect,
            brightness: 1.0,
            gamma: 2.2,
            scratch: Vec::new(),
        }
    }

    pub fn effect(&self) -> &Effect {
        &self.effect
    }

    pub fn effect_mut(&mut self) -> &mut Effect {
        &mut self.effect
    }

    pub fn set_effect(&mut self, effect: Effect) {
        self.effect = effect;
    }

    pub fn brightness(&self) -> f32 {
        self.brightness
    }

    pub fn gamma(&self) -> f32 {
        self.gamma
    }

    pub fn set_brightness(&mut self, v: f32) {
        self.brightness = MASTER_PARAMS[0].clamp_float(v);
    }

    pub fn set_gamma(&mut self, v: f32) {
        self.gamma = MASTER_PARAMS[1].clamp_float(v);
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        match name {
            "brightness" => Some(ParamValue::Float(self.brightness)),
            "gamma" => Some(ParamValue::Float(self.gamma)),
            _ => self.effect.param(name),
        }
    }

    pub fn set_param(&mut self, name: &str, value: ParamValue) -> bool {
        match (name, value) {
            ("brightness", ParamValue::Float(v)) => {
                self.set_brightness(v);
                true
            }
            ("gamma", ParamValue::Float(v)) => {
                self.set_gamma(v);
                true
            }
            _ => self.effect.set_param(name, value),
        }
    }

    pub fn event(&mut self, e: &Event) {
        self.effect.event(e);
    }

    /// Render one sRGB frame: one color per input key, same order.
    /// `out` entries past the key count are filled black; if `out`
    /// is shorter than `keys`, only the leading keys are written.
    pub fn render(&mut self, keys: &[KeyPos], t: f32, out: &mut [Rgb]) {
        let n = keys.len().max(out.len());
        if self.scratch.len() < n {
            self.scratch.resize(n, LinearRgb::BLACK);
        }
        self.effect
            .render(keys, finite_or(t, 0.0), &mut self.scratch[..n]);
        let (b, g) = (clamp01(self.brightness), self.gamma);
        for (px, lin) in out.iter_mut().zip(self.scratch.iter()) {
            *px = lin.to_srgb(b, g);
        }
    }
}

#[cfg(test)]
#[path = "effect_tests.rs"]
mod tests;
