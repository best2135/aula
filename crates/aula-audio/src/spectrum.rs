use std::sync::Arc;

use rustfft::Fft;
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;

#[cfg(test)]
#[path = "spectrum_tests.rs"]
mod tests;

/// Number of frequency bands reported by [`Spectrum::push`].
pub const BAND_COUNT: usize = 16;

/// Samples covered by one FFT window.
const FFT_LEN: usize = 2048;
/// New samples needed before another FFT runs.
const HOP_LEN: usize = 512;
/// Lowest band edge, in Hz.
const LOW_HZ: f32 = 40.0;
/// Highest band edge, in Hz.
const HIGH_HZ: f32 = 16_000.0;
/// Dynamic range shown below the auto-gain peak, in dB.
const RANGE_DB: f32 = 48.0;
/// Slowest the auto-gain peak is allowed to fall, in dB. Silence sits at
/// `MIN_PEAK_DB - RANGE_DB`, so silence stays at zero however long it lasts.
const MIN_PEAK_DB: f32 = -72.0;
/// Magnitude floor for the dB conversion; full silence lands here.
const MIN_MAGNITUDE: f32 = 1e-6;
/// Per-analysis release of the auto-gain peak towards quieter material.
/// At roughly 60 analyses a second this is a time constant of seconds.
const PEAK_RELEASE: f32 = 0.002;
/// Smoothing applied when a band is rising (fast attack).
const ATTACK: f32 = 0.7;
/// Smoothing applied when a band is falling (slow release).
const RELEASE: f32 = 0.12;

/// Pure mono-to-bands analysis. Owns every buffer it needs, so
/// [`push`](Spectrum::push) does not allocate.
pub struct Spectrum {
    plan: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    window_sum: f32,
    band_bins: [(usize, usize); BAND_COUNT],
    ring: Vec<f32>,
    write_pos: usize,
    filled: usize,
    since_analysis: usize,
    fft_buffer: Vec<Complex<f32>>,
    fft_scratch: Vec<Complex<f32>>,
    bands: [f32; BAND_COUNT],
    peak_db: f32,
}

impl Spectrum {
    /// Create an analyser for mono samples at `sample_rate` Hz.
    pub fn new(sample_rate: u32) -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let plan = planner.plan_fft_forward(FFT_LEN);

        let window: Vec<f32> = (0..FFT_LEN)
            .map(|i| {
                let phase = 2.0 * std::f32::consts::PI * i as f32 / (FFT_LEN - 1) as f32;
                0.5 - 0.5 * phase.cos()
            })
            .collect();
        let window_sum: f32 = window.iter().sum();

        let bin_hz = sample_rate as f32 / FFT_LEN as f32;
        let nyquist = sample_rate as f32 / 2.0;
        let mut band_bins = [(1, 2); BAND_COUNT];
        for (index, slot) in band_bins.iter_mut().enumerate() {
            let lo = edge_hz(index);
            let hi = edge_hz(index + 1).min(nyquist);
            let start = ((lo / bin_hz).ceil() as usize).clamp(1, FFT_LEN / 2 - 1);
            let end = ((hi / bin_hz).ceil() as usize).clamp(start + 1, FFT_LEN / 2);
            *slot = (start, end);
        }

        Self {
            plan,
            window,
            window_sum,
            band_bins,
            ring: vec![0.0; FFT_LEN],
            write_pos: 0,
            filled: 0,
            since_analysis: 0,
            fft_buffer: vec![Complex::new(0.0, 0.0); FFT_LEN],
            fft_scratch: vec![Complex::new(0.0, 0.0); FFT_LEN],
            bands: [0.0; BAND_COUNT],
            peak_db: MIN_PEAK_DB,
        }
    }

    /// Add mono samples and return the latest bands, each in `0.0..=1.0`.
    ///
    /// An FFT runs only once at least [`HOP_LEN`] new samples have arrived;
    /// before that the previous bands are returned unchanged.
    pub fn push(&mut self, samples: &[f32]) -> [f32; BAND_COUNT] {
        for &sample in samples {
            let sample = if sample.is_finite() { sample } else { 0.0 };
            self.ring[self.write_pos] = sample;
            self.write_pos = (self.write_pos + 1) % FFT_LEN;
        }
        self.filled = (self.filled + samples.len()).min(FFT_LEN);
        self.since_analysis += samples.len();
        if self.since_analysis >= HOP_LEN {
            self.since_analysis = 0;
            self.analyse();
        }
        self.bands
    }

    fn analyse(&mut self) {
        // Window the most recent FFT_LEN samples, oldest first, zero padded
        // at the front while fewer than FFT_LEN samples have ever arrived.
        let start = (self.write_pos + FFT_LEN - self.filled) % FFT_LEN;
        let padding = FFT_LEN - self.filled;
        for offset in 0..FFT_LEN {
            let value = if offset < padding {
                0.0
            } else {
                self.ring[(start + offset - padding) % FFT_LEN]
            };
            let sample = value * self.window[offset];
            self.fft_buffer[offset] = Complex::new(sample, 0.0);
        }
        self.plan
            .process_with_scratch(&mut self.fft_buffer, &mut self.fft_scratch);

        let scale = 2.0 / self.window_sum;
        let mut band_db = [0.0f32; BAND_COUNT];
        let mut peak_db = f32::NEG_INFINITY;
        for (index, &(lo, hi)) in self.band_bins.iter().enumerate() {
            let mut power = 0.0f32;
            for bin in &self.fft_buffer[lo..hi] {
                let magnitude = (bin.re * bin.re + bin.im * bin.im).sqrt() * scale;
                power += magnitude * magnitude;
            }
            let rms = (power / (hi - lo) as f32).sqrt();
            let db = 20.0 * rms.max(MIN_MAGNITUDE).log10();
            band_db[index] = db;
            peak_db = peak_db.max(db);
        }

        // Slow auto-gain: rise to a louder peak at once, fall towards
        // quieter material over seconds, never below MIN_PEAK_DB.
        if peak_db > self.peak_db {
            self.peak_db = peak_db;
        } else {
            let target = peak_db.max(MIN_PEAK_DB);
            self.peak_db += (target - self.peak_db) * PEAK_RELEASE;
        }
        self.peak_db = self.peak_db.max(MIN_PEAK_DB);

        let floor_db = self.peak_db - RANGE_DB;
        for (index, &db) in band_db.iter().enumerate() {
            let target = ((db - floor_db) / RANGE_DB).clamp(0.0, 1.0);
            let target = if target.is_finite() { target } else { 0.0 };
            let current = self.bands[index];
            let coefficient = if target > current { ATTACK } else { RELEASE };
            self.bands[index] = current + (target - current) * coefficient;
        }
    }
}

/// Band edge `index` for `index` in `0..=BAND_COUNT`, log spaced.
fn edge_hz(index: usize) -> f32 {
    LOW_HZ * (HIGH_HZ / LOW_HZ).powf(index as f32 / BAND_COUNT as f32)
}
