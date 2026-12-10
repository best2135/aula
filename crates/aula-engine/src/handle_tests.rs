use std::time::Duration;

use aula_fx::Effect;
use aula_fx::ParamValue;

use crate::Config;
use crate::DeviceInfo;
use crate::EngineHandle;
use crate::State;
use crate::StreamingMode;

/// Preview-only config: no dongle is opened and nothing is sent, so
/// these tests never touch hardware.
fn preview_config() -> Config {
    Config {
        effect: Effect::rainbow_wave_default(),
        fps: 60,
        connect: false,
        input: false,
        audio: false,
        ..Config::default()
    }
}

#[test]
fn start_runs_and_reaches_running_state() {
    let handle = EngineHandle::start(preview_config());
    // The loop connects (in preview mode, instantly) on its first pass.
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while handle.status() != State::Running {
        assert!(
            std::time::Instant::now() < deadline,
            "loop never reached Running"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    handle.stop();
}

#[test]
fn device_info_stays_unknown_in_preview_mode() {
    // Preview-only mode opens no dongle, so nothing can be learned
    // about a real device; the fields stay None rather than stale.
    let handle = EngineHandle::start(preview_config());
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while handle.status() != State::Running {
        assert!(
            std::time::Instant::now() < deadline,
            "loop never reached Running"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(handle.device_info(), DeviceInfo::default());
    handle.stop();
}

#[test]
fn subscriber_receives_rendered_frames() {
    let handle = EngineHandle::start(preview_config());
    let frames = handle.subscribe_frames();
    let snapshot = frames
        .recv_timeout(Duration::from_secs(2))
        .ok()
        .unwrap_or_else(|| panic!("no frame received within 2s"));
    // Rainbow wave lights every key, so the frame is not empty.
    assert!(!snapshot.frame.is_empty());
    assert!(handle.stats().frames_rendered > 0);
    handle.stop();
}

fn wait_until_running(handle: &EngineHandle) {
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while handle.status() != State::Running {
        assert!(
            std::time::Instant::now() < deadline,
            "loop never reached Running"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn streaming_mode_defaults_to_software() {
    assert_eq!(Config::default().streaming, StreamingMode::Software);
    let handle = EngineHandle::start(preview_config());
    assert_eq!(handle.streaming_mode(), StreamingMode::Software);
    wait_until_running(&handle);
    assert_eq!(handle.streaming_mode(), StreamingMode::Software);
    handle.stop();
}

#[test]
fn config_streaming_mode_is_the_initial_mode() {
    let handle = EngineHandle::start(Config {
        streaming: StreamingMode::Onboard,
        ..preview_config()
    });
    // The mode is known from the config before the first tick.
    assert_eq!(handle.streaming_mode(), StreamingMode::Onboard);
    wait_until_running(&handle);
    assert_eq!(handle.streaming_mode(), StreamingMode::Onboard);
    handle.stop();
}

#[test]
fn set_streaming_mode_toggles_and_is_reported_back() {
    let handle = EngineHandle::start(preview_config());
    wait_until_running(&handle);
    assert_eq!(handle.streaming_mode(), StreamingMode::Software);
    assert!(handle.set_streaming_mode(StreamingMode::Onboard));
    assert_eq!(handle.streaming_mode(), StreamingMode::Onboard);
    assert!(handle.set_streaming_mode(StreamingMode::Software));
    assert_eq!(handle.streaming_mode(), StreamingMode::Software);
    // Redundant switches are accepted and change nothing.
    assert!(handle.set_streaming_mode(StreamingMode::Software));
    assert_eq!(handle.streaming_mode(), StreamingMode::Software);
    handle.stop();
}

#[test]
fn preview_frames_keep_flowing_in_onboard_mode() {
    // Onboard mode sends nothing to a device, but the loop is still
    // running, so preview subscribers keep receiving rendered frames.
    let handle = EngineHandle::start(Config {
        streaming: StreamingMode::Onboard,
        ..preview_config()
    });
    let frames = handle.subscribe_frames();
    let snapshot = frames
        .recv_timeout(Duration::from_secs(2))
        .ok()
        .unwrap_or_else(|| panic!("no frame received in onboard mode within 2s"));
    assert!(!snapshot.frame.is_empty());
    assert!(handle.set_streaming_mode(StreamingMode::Software));
    let snapshot = frames
        .recv_timeout(Duration::from_secs(2))
        .ok()
        .unwrap_or_else(|| panic!("no frame received after switching back within 2s"));
    assert!(!snapshot.frame.is_empty());
    assert_eq!(handle.streaming_mode(), StreamingMode::Software);
    handle.stop();
}

#[test]
fn commands_are_accepted_while_running() {
    let handle = EngineHandle::start(preview_config());
    assert!(handle.set_effect(Effect::static_default()));
    assert!(handle.set_param("brightness", ParamValue::Float(0.5)));
    assert!(handle.set_brightness(0.75));
    assert!(handle.set_gamma(1.8));
    handle.stop();
}

#[test]
fn drop_stops_the_loop() {
    let handle = EngineHandle::start(preview_config());
    let frames = handle.subscribe_frames();
    drop(handle);
    // The forwarder ends once the loop's senders are gone, so the
    // channel disconnects instead of blocking forever.
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        match frames.try_recv() {
            Ok(_) => {}
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                assert!(
                    std::time::Instant::now() < deadline,
                    "frame channel never disconnected after drop"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
        }
    }
}
