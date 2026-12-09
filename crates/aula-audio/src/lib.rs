//! Output-audio capture for the AULA F75 lighting effects.
//!
//! Capture uses the PulseAudio simple API (`libpulse-simple-binding`) against
//! pipewire-pulse and its `@DEFAULT_MONITOR@` device, because that needs only
//! the libpulse client library already present alongside PipeWire and gives a
//! plain blocking read, whereas the native PipeWire API needs stream and
//! registry state machines and ALSA cannot reach a sink monitor at all.
//!
//! [`AudioSource::start`] captures the default sink's monitor on its own
//! thread; [`Spectrum`] is the pure analysis half and needs no audio server.

mod capture;
mod spectrum;

pub use capture::AudioSource;
pub use capture::Error;
pub use spectrum::BAND_COUNT;
pub use spectrum::Spectrum;
