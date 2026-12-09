mod audio_bars;
mod aurora;
mod breathing;
mod heatmap;
mod rainbow_wave;
mod ripple;
mod spectrum;
mod starlight;
mod static_effect;

pub use audio_bars::AudioBarsEffect;
pub use aurora::AuroraEffect;
pub use breathing::BreathingEffect;
pub use heatmap::HeatmapEffect;
pub use rainbow_wave::RainbowWaveEffect;
pub use ripple::RippleEffect;
pub use spectrum::SpectrumEffect;
pub use starlight::StarlightEffect;
pub use static_effect::StaticEffect;

pub(crate) use audio_bars::PARAMS as AUDIO_BARS_PARAMS;
pub(crate) use aurora::PARAMS as AURORA_PARAMS;
pub(crate) use breathing::PARAMS as BREATHING_PARAMS;
pub(crate) use heatmap::PARAMS as HEATMAP_PARAMS;
pub(crate) use rainbow_wave::PARAMS as RAINBOW_WAVE_PARAMS;
pub(crate) use ripple::PARAMS as RIPPLE_PARAMS;
pub(crate) use spectrum::PARAMS as SPECTRUM_PARAMS;
pub(crate) use starlight::PARAMS as STARLIGHT_PARAMS;
pub(crate) use static_effect::PARAMS as STATIC_PARAMS;
