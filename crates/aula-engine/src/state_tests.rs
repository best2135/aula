use std::time::Duration;

use crate::state::Action;
use crate::state::Event;
use crate::state::State;
use crate::state::backoff;
use crate::state::step;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn keyframe() -> Action {
    Action::RenderAndSend { keyframe: true }
}

fn delta() -> Action {
    Action::RenderAndSend { keyframe: false }
}

#[test]
fn start_from_disconnected_connects() {
    let (state, actions) = step(State::Disconnected, Event::Start);
    assert_eq!(state, State::Connecting { attempt: 1 });
    assert_eq!(actions, vec![Action::Connect]);
}

#[test]
fn tick_from_disconnected_also_connects() {
    let (state, actions) = step(State::Disconnected, Event::Tick { now: ms(10) });
    assert_eq!(state, State::Connecting { attempt: 1 });
    assert_eq!(actions, vec![Action::Connect]);
}

#[test]
fn connected_forces_a_keyframe() {
    let (state, actions) = step(
        State::Connecting { attempt: 1 },
        Event::Connected { now: ms(5) },
    );
    assert_eq!(state, State::Running);
    assert_eq!(actions, vec![keyframe()]);
}

#[test]
fn running_tick_sends_a_delta() {
    let (state, actions) = step(State::Running, Event::Tick { now: ms(33) });
    assert_eq!(state, State::Running);
    assert_eq!(actions, vec![delta()]);
}

#[test]
fn connect_failure_enters_unresponsive_with_first_backoff() {
    let (state, actions) = step(
        State::Connecting { attempt: 1 },
        Event::ConnectFailed { now: ms(100) },
    );
    assert_eq!(
        state,
        State::Unresponsive {
            failures: 1,
            retry_at: ms(100) + ms(250),
        }
    );
    assert!(actions.is_empty());
}

#[test]
fn send_failure_while_running_enters_unresponsive() {
    let (state, actions) = step(State::Running, Event::SendFailed { now: ms(1000) });
    assert_eq!(
        state,
        State::Unresponsive {
            failures: 1,
            retry_at: ms(1000) + ms(250),
        }
    );
    assert!(actions.is_empty());
}

#[test]
fn send_failure_while_connecting_counts_as_failed_attempt() {
    let (state, _) = step(
        State::Connecting { attempt: 3 },
        Event::SendFailed { now: ms(0) },
    );
    assert_eq!(
        state,
        State::Unresponsive {
            failures: 3,
            retry_at: ms(0) + ms(1000),
        }
    );
}

#[test]
fn tick_before_retry_only_renders_for_preview() {
    let waiting = State::Unresponsive {
        failures: 2,
        retry_at: ms(500),
    };
    let (state, actions) = step(waiting, Event::Tick { now: ms(499) });
    assert_eq!(state, waiting);
    assert_eq!(actions, vec![Action::RenderOnly]);
}

#[test]
fn tick_at_retry_deadline_reconnects_with_next_attempt() {
    let waiting = State::Unresponsive {
        failures: 2,
        retry_at: ms(500),
    };
    let (state, actions) = step(waiting, Event::Tick { now: ms(500) });
    assert_eq!(state, State::Connecting { attempt: 3 });
    assert_eq!(actions, vec![Action::Connect]);
}

#[test]
fn asleep_keyboard_wake_cycle_forces_keyframe_on_recovery() {
    // Running, then the keyboard falls asleep mid-stream.
    let (state, _) = step(State::Running, Event::SendFailed { now: ms(10_000) });
    assert!(matches!(state, State::Unresponsive { failures: 1, .. }));
    // Ticks during the outage only render; the deadline passes and the
    // loop tries to reconnect.
    let (state, actions) = step(state, Event::Tick { now: ms(10_100) });
    assert_eq!(actions, vec![Action::RenderOnly]);
    let (state, actions) = step(state, Event::Tick { now: ms(10_250) });
    assert_eq!(state, State::Connecting { attempt: 2 });
    assert_eq!(actions, vec![Action::Connect]);
    // A failed reconnect backs off further.
    let (state, _) = step(state, Event::ConnectFailed { now: ms(10_300) });
    assert_eq!(
        state,
        State::Unresponsive {
            failures: 2,
            retry_at: ms(10_300) + ms(500),
        }
    );
    // The keyboard wakes: connected again, and the first frame out is
    // a keyframe because nothing is known any more about what it shows.
    let (state, actions) = step(state, Event::Tick { now: ms(10_800) });
    assert_eq!(actions, vec![Action::Connect]);
    let (state, actions) = step(state, Event::Connected { now: ms(10_810) });
    assert_eq!(state, State::Running);
    assert_eq!(actions, vec![keyframe()]);
    // And steady ticks are deltas again.
    let (_, actions) = step(state, Event::Tick { now: ms(10_845) });
    assert_eq!(actions, vec![delta()]);
}

#[test]
fn connected_while_unresponsive_recovers_with_keyframe() {
    let waiting = State::Unresponsive {
        failures: 4,
        retry_at: ms(9000),
    };
    let (state, actions) = step(waiting, Event::Connected { now: ms(9000) });
    assert_eq!(state, State::Running);
    assert_eq!(actions, vec![keyframe()]);
}

#[test]
fn backoff_doubles_then_caps() {
    assert_eq!(backoff(0), ms(250));
    assert_eq!(backoff(1), ms(250));
    assert_eq!(backoff(2), ms(500));
    assert_eq!(backoff(3), ms(1000));
    assert_eq!(backoff(4), ms(2000));
    assert_eq!(backoff(5), ms(4000));
    assert_eq!(backoff(6), Duration::from_secs(5));
    assert_eq!(backoff(100), Duration::from_secs(5));
}

#[test]
fn stop_from_any_state_shuts_down() {
    let states = [
        State::Disconnected,
        State::Connecting { attempt: 2 },
        State::Running,
        State::Unresponsive {
            failures: 1,
            retry_at: ms(100),
        },
    ];
    for state in states {
        let (next, actions) = step(state, Event::Stop);
        assert_eq!(next, State::Stopped);
        assert_eq!(actions, vec![Action::Shutdown]);
    }
}

#[test]
fn stopped_absorbs_every_event() {
    let events = [
        Event::Start,
        Event::Tick { now: ms(1) },
        Event::Connected { now: ms(1) },
        Event::ConnectFailed { now: ms(1) },
        Event::SendFailed { now: ms(1) },
        Event::Stop,
    ];
    for event in events {
        let (state, actions) = step(State::Stopped, event);
        assert_eq!(state, State::Stopped);
        assert!(actions.is_empty());
    }
}

#[test]
fn redundant_events_do_not_disturb_running() {
    let (state, actions) = step(State::Running, Event::Start);
    assert_eq!(state, State::Running);
    assert!(actions.is_empty());
    let (state, actions) = step(State::Running, Event::Connected { now: ms(1) });
    assert_eq!(state, State::Running);
    assert!(actions.is_empty());
}

#[test]
fn failures_while_unresponsive_do_not_shorten_the_wait() {
    let waiting = State::Unresponsive {
        failures: 2,
        retry_at: ms(750),
    };
    let (state, actions) = step(waiting, Event::SendFailed { now: ms(300) });
    assert_eq!(state, waiting);
    assert!(actions.is_empty());
    let (state, actions) = step(waiting, Event::ConnectFailed { now: ms(300) });
    assert_eq!(state, waiting);
    assert!(actions.is_empty());
}

#[test]
fn connecting_waits_for_its_outcome() {
    let connecting = State::Connecting { attempt: 2 };
    let (state, actions) = step(connecting, Event::Tick { now: ms(50) });
    assert_eq!(state, connecting);
    assert!(actions.is_empty());
}
