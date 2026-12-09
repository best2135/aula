//! Software lighting effects for the AULA F75: pure functions from key
//! layout, time and events to one `aula_proto::Rgb` per key. No I/O, no
//! device access, no UI — the same frames drive the keyboard and the
//! on-screen keyboard.
//!
//! `Effect` is an enum rather than a trait because a closed enum lets
//! the UI enumerate every effect and edit its parameters generically
//! from descriptors, with no trait objects or downcasting.
//!
//! All effect math runs in linear light; the [`Engine`] applies master
//! brightness and gamma once, at the end, when encoding to bytes.
//! Rendering a steady layout allocates nothing after the first frame:
//! effect state (ripples, heat, audio levels) lives in fixed-size
//! buffers and the engine reuses one scratch buffer.

mod color;
mod effect;
mod effects;
mod params;

pub use color::LinearRgb;
pub use effect::Effect;
pub use effect::EffectSpec;
pub use effect::Engine;
pub use effect::Event;
pub use effect::KeyPos;
pub use effect::MASTER_PARAMS;
pub use effect::SPECS;
pub use effects::AudioBarsEffect;
pub use effects::AuroraEffect;
pub use effects::BreathingEffect;
pub use effects::HeatmapEffect;
pub use effects::RainbowWaveEffect;
pub use effects::RippleEffect;
pub use effects::SpectrumEffect;
pub use effects::StarlightEffect;
pub use effects::StaticEffect;
pub use params::ParamDescriptor;
pub use params::ParamKind;
pub use params::ParamValue;
