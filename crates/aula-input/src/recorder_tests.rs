#![allow(clippy::unwrap_used)]

use std::time::Duration;

use super::*;

const A: u8 = 0x04;
const B: u8 = 0x05;
const C: u8 = 0x06;

fn config(delay_mode: DelayMode) -> RecorderConfig {
    RecorderConfig {
        delay_mode,
        ..RecorderConfig::default()
    }
}

fn start(config: RecorderConfig) -> RecorderState {
    let (state, effects) = step(RecorderState::default(), RecorderEvent::Start { config });
    assert!(effects.is_empty(), "start produces no effects: {effects:?}");
    assert!(state.is_recording());
    assert!(state.steps().is_empty());
    state
}

fn key(state: RecorderState, usage: u8, down: bool, at: Duration) -> RecorderState {
    let (state, effects) = step(state, RecorderEvent::Key { usage, down, at });
    assert!(
        effects.is_empty(),
        "key events produce no effects: {effects:?}"
    );
    state
}

fn finish(state: RecorderState, at: Duration) -> Vec<RecordedStep> {
    let (state, effects) = step(state, RecorderEvent::Stop { at });
    assert_eq!(state, RecorderState::Idle);
    match effects.as_slice() {
        [RecorderEffect::Finished(steps)] => steps.clone(),
        other => panic!("expected one finished effect, got {other:?}"),
    }
}

#[test]
fn defaults_match_the_f75_delay_cap() {
    assert_eq!(DEFAULT_MAX_DELAY_MS, 0xFFFFF);
    assert_eq!(DelayMode::default(), DelayMode::Recorded);
    assert_eq!(
        RecorderConfig::default(),
        RecorderConfig {
            delay_mode: DelayMode::Recorded,
            max_delay_ms: DEFAULT_MAX_DELAY_MS,
            release_held_on_stop: true,
        }
    );
    assert_eq!(RecorderState::default(), RecorderState::Idle);
    assert!(!RecorderState::Idle.is_recording());
    assert!(RecorderState::Idle.steps().is_empty());
}

#[test]
fn idle_ignores_key_and_stop_events() {
    let (state, effects) = step(
        RecorderState::Idle,
        RecorderEvent::Key {
            usage: A,
            down: true,
            at: Duration::ZERO,
        },
    );
    assert_eq!(state, RecorderState::Idle);
    assert!(effects.is_empty());

    let (state, effects) = step(state, RecorderEvent::Stop { at: Duration::ZERO });
    assert_eq!(state, RecorderState::Idle);
    assert!(effects.is_empty());
}

#[test]
fn recorded_mode_uses_the_real_gaps() {
    let state = start(RecorderConfig::default());
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, A, false, Duration::from_millis(100));
    let state = key(state, B, true, Duration::from_millis(250));
    // Same timestamp as the previous event: no delay step.
    let state = key(state, B, false, Duration::from_millis(250));
    assert!(state.is_recording());
    assert_eq!(
        state.steps(),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(100),
            RecordedStep::KeyUp(A),
            RecordedStep::DelayMs(150),
            RecordedStep::KeyDown(B),
            RecordedStep::KeyUp(B),
        ]
    );
    assert_eq!(
        finish(state, Duration::from_millis(250)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(100),
            RecordedStep::KeyUp(A),
            RecordedStep::DelayMs(150),
            RecordedStep::KeyDown(B),
            RecordedStep::KeyUp(B),
        ]
    );
}

#[test]
fn recorded_mode_truncates_to_whole_milliseconds() {
    let state = start(RecorderConfig::default());
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, A, false, Duration::from_micros(1500));
    assert_eq!(
        finish(state, Duration::from_micros(1500)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(1),
            RecordedStep::KeyUp(A),
        ]
    );
}

#[test]
fn fixed_mode_ignores_the_real_gaps() {
    let state = start(config(DelayMode::FixedMs(50)));
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, A, false, Duration::from_millis(9999));
    let state = key(state, B, true, Duration::from_millis(10_000));
    let state = key(state, B, false, Duration::from_millis(10_001));
    assert_eq!(
        finish(state, Duration::from_millis(10_001)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(50),
            RecordedStep::KeyUp(A),
            RecordedStep::DelayMs(50),
            RecordedStep::KeyDown(B),
            RecordedStep::DelayMs(50),
            RecordedStep::KeyUp(B),
        ]
    );
}

#[test]
fn fixed_mode_of_zero_emits_no_delays() {
    let state = start(config(DelayMode::FixedMs(0)));
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, A, false, Duration::from_millis(500));
    assert_eq!(
        finish(state, Duration::from_millis(500)),
        [RecordedStep::KeyDown(A), RecordedStep::KeyUp(A)]
    );
}

#[test]
fn no_delay_mode_emits_no_delays() {
    let state = start(config(DelayMode::None));
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, A, false, Duration::from_millis(500));
    let state = key(state, B, true, Duration::from_millis(900));
    let state = key(state, B, false, Duration::from_millis(1000));
    assert_eq!(
        finish(state, Duration::from_millis(1000)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::KeyUp(A),
            RecordedStep::KeyDown(B),
            RecordedStep::KeyUp(B),
        ]
    );
}

#[test]
fn auto_repeat_presses_are_deduplicated() {
    let state = start(RecorderConfig::default());
    let state = key(state, A, true, Duration::ZERO);
    let before_repeat = state.clone();
    let state = key(state, A, true, Duration::from_millis(100));
    assert_eq!(state, before_repeat);
    // The ignored repeat does not reset the clock: the release still
    // measures its delay from the original press.
    let state = key(state, A, false, Duration::from_millis(150));
    assert_eq!(
        finish(state, Duration::from_millis(150)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(150),
            RecordedStep::KeyUp(A),
        ]
    );
}

#[test]
fn orphan_keyups_are_ignored() {
    let state = start(RecorderConfig::default());
    let state = key(state, A, false, Duration::ZERO);
    assert!(state.steps().is_empty());
    let state = key(state, A, true, Duration::from_millis(100));
    let state = key(state, A, false, Duration::from_millis(300));
    // A second release is not held either, and does not reset the clock.
    let state = key(state, A, false, Duration::from_millis(400));
    let state = key(state, B, true, Duration::from_millis(600));
    let state = key(state, B, false, Duration::from_millis(600));
    assert_eq!(
        finish(state, Duration::from_millis(600)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(200),
            RecordedStep::KeyUp(A),
            RecordedStep::DelayMs(300),
            RecordedStep::KeyDown(B),
            RecordedStep::KeyUp(B),
        ]
    );
}

#[test]
fn usage_zero_is_ignored() {
    let state = start(RecorderConfig::default());
    let state = key(state, 0, true, Duration::ZERO);
    let state = key(state, 0, false, Duration::from_millis(50));
    assert!(state.steps().is_empty());
    let state = key(state, A, true, Duration::from_millis(100));
    let state = key(state, 0, true, Duration::from_millis(150));
    let state = key(state, A, false, Duration::from_millis(300));
    assert_eq!(
        finish(state, Duration::from_millis(300)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(200),
            RecordedStep::KeyUp(A),
        ]
    );
}

#[test]
fn stop_releases_held_keys_in_reverse_press_order() {
    let state = start(RecorderConfig::default());
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, B, true, Duration::from_millis(50));
    let state = key(state, C, true, Duration::from_millis(100));
    // One recorded gap to the stop time, then the releases land
    // together at the stop time with no gaps between them.
    assert_eq!(
        finish(state, Duration::from_millis(400)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(50),
            RecordedStep::KeyDown(B),
            RecordedStep::DelayMs(50),
            RecordedStep::KeyDown(C),
            RecordedStep::DelayMs(300),
            RecordedStep::KeyUp(C),
            RecordedStep::KeyUp(B),
            RecordedStep::KeyUp(A),
        ]
    );
}

#[test]
fn stop_without_release_keeps_held_keys_down() {
    let config = RecorderConfig {
        release_held_on_stop: false,
        ..RecorderConfig::default()
    };
    let state = start(config);
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, B, true, Duration::from_millis(50));
    assert_eq!(
        finish(state, Duration::from_millis(400)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(50),
            RecordedStep::KeyDown(B),
        ]
    );
}

#[test]
fn stop_releases_in_fixed_mode_get_a_delay_each() {
    let state = start(config(DelayMode::FixedMs(25)));
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, B, true, Duration::from_millis(10));
    assert_eq!(
        finish(state, Duration::from_millis(999)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(25),
            RecordedStep::KeyDown(B),
            RecordedStep::DelayMs(25),
            RecordedStep::KeyUp(B),
            RecordedStep::DelayMs(25),
            RecordedStep::KeyUp(A),
        ]
    );
}

#[test]
fn stop_releases_in_no_delay_mode_get_no_delays() {
    let state = start(config(DelayMode::None));
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, B, true, Duration::from_millis(10));
    assert_eq!(
        finish(state, Duration::from_millis(999)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::KeyDown(B),
            RecordedStep::KeyUp(B),
            RecordedStep::KeyUp(A),
        ]
    );
}

#[test]
fn recorded_delays_clamp_to_max_delay_ms() {
    let config = RecorderConfig {
        max_delay_ms: 100,
        ..RecorderConfig::default()
    };
    let state = start(config);
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, A, false, Duration::from_millis(5000));
    assert_eq!(
        finish(state, Duration::from_millis(5000)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(100),
            RecordedStep::KeyUp(A),
        ]
    );
}

#[test]
fn fixed_delays_clamp_to_max_delay_ms() {
    let config = RecorderConfig {
        delay_mode: DelayMode::FixedMs(5000),
        max_delay_ms: 100,
        ..RecorderConfig::default()
    };
    let state = start(config);
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, A, false, Duration::from_millis(5000));
    assert_eq!(
        finish(state, Duration::from_millis(5000)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::DelayMs(100),
            RecordedStep::KeyUp(A),
        ]
    );
}

#[test]
fn non_monotonic_timestamps_never_go_backwards() {
    let state = start(RecorderConfig::default());
    let state = key(state, A, true, Duration::from_millis(100));
    // Backwards: saturates to no delay, and the clock stays at 100ms.
    let state = key(state, A, false, Duration::from_millis(50));
    let state = key(state, B, true, Duration::from_millis(120));
    let state = key(state, B, false, Duration::from_millis(10));
    assert_eq!(
        finish(state, Duration::from_millis(10)),
        [
            RecordedStep::KeyDown(A),
            RecordedStep::KeyUp(A),
            RecordedStep::DelayMs(20),
            RecordedStep::KeyDown(B),
            RecordedStep::KeyUp(B),
        ]
    );

    // A stop earlier than the last event releases with no delay.
    let state = start(RecorderConfig::default());
    let state = key(state, A, true, Duration::from_millis(100));
    assert_eq!(
        finish(state, Duration::from_millis(50)),
        [RecordedStep::KeyDown(A), RecordedStep::KeyUp(A)]
    );
}

#[test]
fn stopping_twice_and_keying_after_stop_are_clean() {
    let state = start(RecorderConfig::default());
    assert_eq!(finish(state, Duration::ZERO), Vec::<RecordedStep>::new());

    let state = RecorderState::Idle;
    let state = key(state, A, true, Duration::ZERO);
    assert_eq!(state, RecorderState::Idle);
    let (state, effects) = step(state, RecorderEvent::Stop { at: Duration::ZERO });
    assert_eq!(state, RecorderState::Idle);
    assert!(effects.is_empty());
}

#[test]
fn restarting_discards_the_previous_recording() {
    let state = start(RecorderConfig::default());
    let state = key(state, A, true, Duration::ZERO);
    let state = key(state, B, true, Duration::from_millis(10));

    let (state, effects) = step(
        state,
        RecorderEvent::Start {
            config: config(DelayMode::None),
        },
    );
    assert!(effects.is_empty());
    assert!(state.is_recording());
    assert!(state.steps().is_empty());

    // A and B were held by the discarded recording only: their
    // releases are orphans now, and the new config applies.
    let state = key(state, A, false, Duration::from_millis(100));
    let state = key(state, C, true, Duration::from_millis(200));
    let state = key(state, C, false, Duration::from_millis(300));
    assert_eq!(
        finish(state, Duration::from_millis(400)),
        [RecordedStep::KeyDown(C), RecordedStep::KeyUp(C)]
    );
}
