#![allow(clippy::unwrap_used)]

use super::*;

const SAMPLE_RATE: u32 = 48_000;

fn sine(freq_hz: f32, amplitude: f32, samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            amplitude * (2.0 * std::f32::consts::PI * freq_hz * t).sin()
        })
        .collect()
}

fn feed_in_chunks(spectrum: &mut Spectrum, samples: &[f32]) -> [f32; BAND_COUNT] {
    let mut bands = [0.0; BAND_COUNT];
    for chunk in samples.chunks(800) {
        bands = spectrum.push(chunk);
    }
    bands
}

#[test]
fn sine_lights_the_band_containing_its_frequency() {
    // Edges are 40 Hz..16 kHz over 16 log steps; 1 kHz falls in band 8
    // (800 Hz..1163 Hz).
    let mut spectrum = Spectrum::new(SAMPLE_RATE);
    let bands = feed_in_chunks(&mut spectrum, &sine(1_000.0, 0.5, 48_000));

    let peak = bands
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
        .unwrap()
        .0;
    assert_eq!(peak, 8);
    assert!(bands[8] > 0.5, "1 kHz band should be well lit: {bands:?}");
}

#[test]
fn silence_gives_all_bands_near_zero() {
    let mut spectrum = Spectrum::new(SAMPLE_RATE);
    let bands = feed_in_chunks(&mut spectrum, &vec![0.0; 48_000]);

    assert!(
        bands.iter().all(|&band| band.abs() < 0.01),
        "silence should stay near zero: {bands:?}"
    );
}

#[test]
fn quiet_and_loud_sines_both_fill_the_range() {
    let mut loud = Spectrum::new(SAMPLE_RATE);
    let loud_bands = feed_in_chunks(&mut loud, &sine(1_000.0, 0.8, 48_000));

    let mut quiet = Spectrum::new(SAMPLE_RATE);
    let quiet_bands = feed_in_chunks(&mut quiet, &sine(1_000.0, 0.001, 48_000));

    assert!(loud_bands[8] > 0.5, "loud sine: {loud_bands:?}");
    assert!(quiet_bands[8] > 0.5, "quiet sine: {quiet_bands:?}");
}

#[test]
fn output_is_always_in_range_and_never_nan() {
    let mut spectrum = Spectrum::new(SAMPLE_RATE);
    let mut samples = sine(440.0, 0.9, 48_000);
    samples[100] = f32::NAN;
    samples[10_000] = f32::INFINITY;
    samples[20_000] = f32::NEG_INFINITY;

    let bands = feed_in_chunks(&mut spectrum, &samples);
    for band in bands {
        assert!(band.is_finite(), "band is not finite: {bands:?}");
        assert!((0.0..=1.0).contains(&band), "band out of range: {bands:?}");
    }

    let after_silence = feed_in_chunks(&mut spectrum, &vec![0.0; 48_000]);
    for band in after_silence {
        assert!(band.is_finite());
        assert!((0.0..=1.0).contains(&band));
    }
}
