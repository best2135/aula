use std::fmt;
use std::io;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::thread::{self, JoinHandle};

use libpulse_binding::def::BufferAttr;
use libpulse_binding::error::PAErr;
use libpulse_binding::sample::Format;
use libpulse_binding::sample::Spec;
use libpulse_binding::stream::Direction;
use libpulse_simple_binding::Simple;

use crate::spectrum::BAND_COUNT;
use crate::spectrum::Spectrum;

/// Sample rate capture is requested at, in Hz. The server resamples the
/// sink monitor to this rate.
const SAMPLE_RATE: u32 = 48_000;
/// Capture channels. The stereo monitor is downmixed to mono for analysis.
const CHANNELS: u8 = 2;
/// PipeWire-Pulse device that follows the default sink's monitor.
const DEVICE: &str = "@DEFAULT_MONITOR@";
/// Frames read per chunk: `SAMPLE_RATE / 60`, so bands publish about 60
/// times a second while audio is flowing.
const FRAMES_PER_CHUNK: usize = (SAMPLE_RATE / 60) as usize;

/// Failure to start capture.
#[derive(Debug)]
pub enum Error {
    /// The audio server rejected the capture stream or a read failed.
    Capture(PAErr),
    /// The requested capture format is not valid.
    InvalidSpec,
    /// The capture thread could not be spawned.
    Spawn(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Capture(error) => write!(f, "audio capture failed: {error}"),
            Self::InvalidSpec => write!(f, "invalid audio capture format"),
            Self::Spawn(error) => write!(f, "could not start capture thread: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Capture(error) => Some(error),
            Self::Spawn(error) => Some(error),
            Self::InvalidSpec => None,
        }
    }
}

impl From<PAErr> for Error {
    fn from(error: PAErr) -> Self {
        Self::Capture(error)
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Spawn(error)
    }
}

/// Live capture of the default sink's monitor.
///
/// Capture runs on its own thread and stops when this value is dropped.
pub struct AudioSource {
    bands: Arc<Mutex<[f32; BAND_COUNT]>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    sample_rate: u32,
}

impl AudioSource {
    /// Connect to the default sink's monitor and start capturing.
    pub fn start() -> Result<Self, Error> {
        let spec = Spec {
            format: Format::F32le,
            channels: CHANNELS,
            rate: SAMPLE_RATE,
        };
        if !spec.is_valid() {
            return Err(Error::InvalidSpec);
        }
        // Small fragments, one per published update, instead of the
        // server default of seconds of buffered audio.
        let attr = BufferAttr {
            maxlength: u32::MAX,
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: (FRAMES_PER_CHUNK * CHANNELS as usize * 4) as u32,
        };
        let stream = Simple::new(
            None,
            "aula-audio",
            Direction::Record,
            Some(DEVICE),
            "Aula output monitor",
            &spec,
            None,
            Some(&attr),
        )?;

        let bands = Arc::new(Mutex::new([0.0; BAND_COUNT]));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_bands = Arc::clone(&bands);
        let thread_stop = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name("aula-audio-capture".to_string())
            .spawn(move || capture_loop(stream, thread_bands, thread_stop))?;

        Ok(Self {
            bands,
            stop,
            handle: Some(handle),
            sample_rate: SAMPLE_RATE,
        })
    }

    /// Latest smoothed bands, each in `0.0..=1.0`.
    pub fn bands(&self) -> [f32; BAND_COUNT] {
        self.bands.lock().map_or([0.0; BAND_COUNT], |bands| *bands)
    }

    /// Device being captured, resolved by the server from the default sink.
    pub fn source_name(&self) -> &str {
        DEVICE
    }

    /// Sample rate capture was requested at, in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
}

impl Drop for AudioSource {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn capture_loop(stream: Simple, bands: Arc<Mutex<[f32; BAND_COUNT]>>, stop: Arc<AtomicBool>) {
    let mut spectrum = Spectrum::new(SAMPLE_RATE);
    let mut raw = vec![0u8; FRAMES_PER_CHUNK * CHANNELS as usize * 4];
    let mut mono = Vec::with_capacity(FRAMES_PER_CHUNK);

    while !stop.load(Ordering::SeqCst) {
        if stream.read(&mut raw).is_err() {
            break;
        }
        mono.clear();
        for frame in raw.as_chunks::<{ 4 * CHANNELS as usize }>().0 {
            let left = f32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]);
            let right = f32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);
            mono.push((left + right) * 0.5);
        }
        let latest = spectrum.push(&mono);
        if let Ok(mut slot) = bands.lock() {
            *slot = latest;
        }
    }
}
