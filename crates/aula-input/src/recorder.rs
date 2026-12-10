//! A pure macro recorder: key presses in, a recorded step list out.
//!
//! [`step`] is the whole machine. It takes the current
//! [`RecorderState`] and a [`RecorderEvent`] (start, one key press or
//! release with its timestamp, or stop) and returns the next state
//! plus any [`RecorderEffect`]s. It performs no I/O and reads no
//! clock: the caller supplies every timestamp, so the same event
//! sequence always records the same steps.
//!
//! A recording is a list of [`RecordedStep`]s: key downs and ups in
//! press order, with the configured inter-step delay inserted before
//! each step after the first. Which delay that is depends on
//! [`DelayMode`]: the real gap between events, a fixed gap, or none.
//! Auto-repeat presses and releases of keys that are not held are
//! dropped, as is usage `0` (no key). On stop, keys still held are
//! released in reverse press order when the config asks for it, and
//! the finished step list comes back in [`RecorderEffect::Finished`].

use std::time::Duration;

#[cfg(test)]
#[path = "recorder_tests.rs"]
mod tests;

/// Longest delay a recording may carry, in milliseconds. Matches
/// the F75 macro buffer's 20-bit delay field cap.
pub const DEFAULT_MAX_DELAY_MS: u32 = 0xFFFFF;

/// How the delay before a recorded step is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DelayMode {
    /// The real gap since the previous recorded event.
    #[default]
    Recorded,
    /// A fixed gap before every step after the first.
    FixedMs(u32),
    /// No delays at all.
    None,
}

/// How a recording session behaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecorderConfig {
    /// Where inter-step delays come from.
    pub delay_mode: DelayMode,
    /// Cap applied to every emitted delay, in milliseconds.
    pub max_delay_ms: u32,
    /// Release keys still held when the recording stops.
    pub release_held_on_stop: bool,
}

impl Default for RecorderConfig {
    fn default() -> Self {
        Self {
            delay_mode: DelayMode::Recorded,
            max_delay_ms: DEFAULT_MAX_DELAY_MS,
            release_held_on_stop: true,
        }
    }
}

/// One step of a finished recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordedStep {
    /// A key went down. The value is a HID keyboard usage ID.
    KeyDown(u8),
    /// A key came up. The value is a HID keyboard usage ID.
    KeyUp(u8),
    /// Wait this many milliseconds before the next step.
    DelayMs(u32),
}

/// What happened, as fed into [`step`] by the caller. Timestamps are
/// on the caller's own clock (`Duration` since whenever it started);
/// only differences between calls matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecorderEvent {
    /// Begin recording with this config. Discards any recording
    /// already in progress.
    Start {
        /// How the new recording behaves.
        config: RecorderConfig,
    },
    /// One key going down or up.
    Key {
        /// HID keyboard usage ID. `0` is ignored.
        usage: u8,
        /// `true` for a press, `false` for a release.
        down: bool,
        /// When the press or release happened, on the caller's clock.
        at: Duration,
    },
    /// End the recording and receive the finished steps.
    Stop {
        /// When recording stopped, on the caller's clock.
        at: Duration,
    },
}

/// What the recording produced. Returned as data by [`step`], never
/// performed by it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecorderEffect {
    /// The recording stopped; these are its steps, in order.
    Finished(Vec<RecordedStep>),
}

/// The recorder's mode. Variants carry only the data valid in them:
/// the recording config, held keys, last event time and accumulated
/// steps exist only while [`RecorderState::Recording`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum RecorderState {
    /// Not recording. Key and stop events are ignored.
    #[default]
    Idle,
    /// A recording is in progress, started but not yet stopped.
    Recording {
        /// How this recording behaves.
        config: RecorderConfig,
        /// Usages currently held down, in press order.
        held: Vec<u8>,
        /// Time of the last recorded event, on the caller's clock.
        /// Never moves backwards.
        last_at: Option<Duration>,
        /// Steps recorded so far, in order.
        steps: Vec<RecordedStep>,
    },
}

impl RecorderState {
    /// `true` while a recording is in progress.
    pub fn is_recording(&self) -> bool {
        matches!(self, RecorderState::Recording { .. })
    }

    /// The steps recorded so far. Empty while idle.
    pub fn steps(&self) -> &[RecordedStep] {
        match self {
            RecorderState::Idle => &[],
            RecorderState::Recording { steps, .. } => steps,
        }
    }
}

/// The delay to insert before a step at `at`, given the previous
/// recorded event time: the clamped recorded gap, the clamped fixed
/// gap, or zero when delays are off.
fn delay_ms(config: &RecorderConfig, last_at: Option<Duration>, at: Duration) -> u32 {
    let raw = match config.delay_mode {
        DelayMode::Recorded => {
            last_at.map_or(0, |previous| at.saturating_sub(previous).as_millis())
        }
        DelayMode::FixedMs(ms) => u128::from(ms),
        DelayMode::None => 0,
    };
    let clamped = raw.min(u128::from(config.max_delay_ms));
    u32::try_from(clamped).unwrap_or(u32::MAX)
}

/// Push the configured delay for a step at `at` onto `steps` (nothing
/// when it clamps to zero), and advance `last_at` to `at` without
/// ever moving it backwards.
fn append_delay(
    steps: &mut Vec<RecordedStep>,
    config: &RecorderConfig,
    last_at: &mut Option<Duration>,
    at: Duration,
) {
    let ms = delay_ms(config, *last_at, at);
    if ms > 0 {
        steps.push(RecordedStep::DelayMs(ms));
    }
    *last_at = Some(match *last_at {
        Some(previous) => previous.max(at),
        None => at,
    });
}

/// Advance the recorder by one event. Pure: no I/O, no clock reads.
///
/// `Start` begins (or restarts) a recording and discards any
/// in-progress one. In [`RecorderState::Idle`], key and stop events
/// are ignored. While recording, usage `0`, auto-repeat presses of an
/// already-held key, and releases of a key that is not held are all
/// ignored, timestamp included, so the next recorded step still
/// measures its delay from the last step that was actually recorded.
/// `Stop` releases any keys still held (in reverse press order) when
/// the config asks for it, inserting the configured delay before
/// each released key that follows another step, then returns the
/// finished steps in [`RecorderEffect::Finished`].
pub fn step(state: RecorderState, event: RecorderEvent) -> (RecorderState, Vec<RecorderEffect>) {
    use RecorderEvent as E;
    use RecorderState as S;
    match (state, event) {
        (_, E::Start { config }) => (
            S::Recording {
                config,
                held: Vec::new(),
                last_at: None,
                steps: Vec::new(),
            },
            Vec::new(),
        ),
        (S::Idle, _) => (S::Idle, Vec::new()),
        (
            S::Recording {
                config,
                mut held,
                mut last_at,
                mut steps,
            },
            E::Key { usage, down, at },
        ) => {
            let ignored =
                usage == 0 || (down && held.contains(&usage)) || (!down && !held.contains(&usage));
            if !ignored {
                if last_at.is_some() {
                    append_delay(&mut steps, &config, &mut last_at, at);
                } else {
                    last_at = Some(at);
                }
                if down {
                    held.push(usage);
                    steps.push(RecordedStep::KeyDown(usage));
                } else {
                    held.retain(|&held_usage| held_usage != usage);
                    steps.push(RecordedStep::KeyUp(usage));
                }
            }
            (
                S::Recording {
                    config,
                    held,
                    last_at,
                    steps,
                },
                Vec::new(),
            )
        }
        (
            S::Recording {
                config,
                mut held,
                mut last_at,
                mut steps,
            },
            E::Stop { at },
        ) => {
            if config.release_held_on_stop {
                while let Some(usage) = held.pop() {
                    if !steps.is_empty() {
                        append_delay(&mut steps, &config, &mut last_at, at);
                    }
                    steps.push(RecordedStep::KeyUp(usage));
                }
            }
            (S::Idle, vec![RecorderEffect::Finished(steps)])
        }
    }
}
