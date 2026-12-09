use std::time::Duration;

use crate::state::Action;
use crate::state::BATTERY_POLL_INTERVAL;
use crate::state::Event;
use crate::state::Machine;
use crate::state::State;
use crate::state::backoff;
use crate::state::step;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn keyframe() -> Action {
    Action::RenderAndSend { keyframe: true }
}

fn delta() -> Action {
    Action::RenderAndSend { keyframe: false }
}

fn running(next_battery_poll_at: Duration) -> Machine {
    Machine::Running {
        next_battery_poll_at,
    }
}

#[test]
fn start_from_disconnected_connects() {
    let (machine, actions) = step(Machine::Disconnected, Event::Start);
    assert_eq!(machine, Machine::Connecting { attempt: 1 });
    assert_eq!(actions, vec![Action::Connect]);
}

#[test]
fn tick_from_disconnected_also_connects() {
    let (machine, actions) = step(Machine::Disconnected, Event::Tick { now: ms(10) });
    assert_eq!(machine, Machine::Connecting { attempt: 1 });
    assert_eq!(actions, vec![Action::Connect]);
}

#[test]
fn connected_polls_battery_once_and_forces_a_keyframe() {
    let (machine, actions) = step(
        Machine::Connecting { attempt: 1 },
        Event::Connected { now: ms(5) },
    );
    assert_eq!(machine, running(ms(5) + BATTERY_POLL_INTERVAL));
    assert_eq!(actions, vec![Action::PollBattery, keyframe()]);
}

#[test]
fn connected_while_disconnected_also_polls_battery() {
    let (machine, actions) = step(Machine::Disconnected, Event::Connected { now: secs(2) });
    assert_eq!(machine, running(secs(62)));
    assert_eq!(actions, vec![Action::PollBattery, keyframe()]);
}

#[test]
fn running_tick_before_poll_deadline_sends_a_delta_without_polling() {
    let (machine, actions) = step(running(secs(60)), Event::Tick { now: secs(59) });
    assert_eq!(machine, running(secs(60)));
    assert_eq!(actions, vec![delta()]);
}

#[test]
fn running_tick_at_poll_deadline_polls_and_reschedules() {
    let (machine, actions) = step(running(secs(60)), Event::Tick { now: secs(60) });
    assert_eq!(machine, running(secs(120)));
    assert_eq!(actions, vec![Action::PollBattery, delta()]);
}

#[test]
fn running_tick_long_after_poll_deadline_polls_once_from_that_tick() {
    // A long stall (or a reconnect that lands late) does not burst a
    // poll per missed interval: one poll, next one interval after now.
    let (machine, actions) = step(running(secs(60)), Event::Tick { now: secs(600) });
    assert_eq!(machine, running(secs(660)));
    assert_eq!(actions, vec![Action::PollBattery, delta()]);
}

#[test]
fn running_polls_every_interval_while_running() {
    // Connected at t=0: poll at 0, then at 60, 120, ...
    let (mut machine, actions) = step(
        Machine::Connecting { attempt: 1 },
        Event::Connected { now: secs(0) },
    );
    assert_eq!(actions, vec![Action::PollBattery, keyframe()]);
    for t in [60, 120, 180] {
        let (next, actions) = step(machine, Event::Tick { now: secs(t) });
        assert_eq!(actions, vec![Action::PollBattery, delta()], "at {t}s");
        machine = next;
        assert_eq!(machine, running(secs(t + 60)));
    }
    let (_, actions) = step(machine, Event::Tick { now: secs(239) });
    assert_eq!(actions, vec![delta()]);
}

#[test]
fn machine_projects_to_the_public_state() {
    assert_eq!(Machine::Disconnected.to_state(), State::Disconnected);
    assert_eq!(
        Machine::Connecting { attempt: 2 }.to_state(),
        State::Connecting { attempt: 2 }
    );
    assert_eq!(running(secs(60)).to_state(), State::Running);
    let waiting = Machine::Unresponsive {
        failures: 3,
        retry_at: secs(9),
    };
    assert_eq!(
        waiting.to_state(),
        State::Unresponsive {
            failures: 3,
            retry_at: secs(9)
        }
    );
    assert_eq!(Machine::Stopped.to_state(), State::Stopped);
}

#[test]
fn connect_failure_enters_unresponsive_with_first_backoff() {
    let (machine, actions) = step(
        Machine::Connecting { attempt: 1 },
        Event::ConnectFailed { now: ms(100) },
    );
    assert_eq!(
        machine,
        Machine::Unresponsive {
            failures: 1,
            retry_at: ms(100) + ms(250),
        }
    );
    assert!(actions.is_empty());
}

#[test]
fn send_failure_while_running_enters_unresponsive() {
    let (machine, actions) = step(running(secs(60)), Event::SendFailed { now: ms(1000) });
    assert_eq!(
        machine,
        Machine::Unresponsive {
            failures: 1,
            retry_at: ms(1000) + ms(250),
        }
    );
    assert!(actions.is_empty());
}

#[test]
fn send_failure_while_connecting_counts_as_failed_attempt() {
    let (machine, _) = step(
        Machine::Connecting { attempt: 3 },
        Event::SendFailed { now: ms(0) },
    );
    assert_eq!(
        machine,
        Machine::Unresponsive {
            failures: 3,
            retry_at: ms(0) + ms(1000),
        }
    );
}

#[test]
fn tick_before_retry_only_renders_for_preview() {
    let waiting = Machine::Unresponsive {
        failures: 2,
        retry_at: ms(500),
    };
    let (machine, actions) = step(waiting, Event::Tick { now: ms(499) });
    assert_eq!(machine, waiting);
    assert_eq!(actions, vec![Action::RenderOnly]);
}

#[test]
fn tick_at_retry_deadline_reconnects_with_next_attempt() {
    let waiting = Machine::Unresponsive {
        failures: 2,
        retry_at: ms(500),
    };
    let (machine, actions) = step(waiting, Event::Tick { now: ms(500) });
    assert_eq!(machine, Machine::Connecting { attempt: 3 });
    assert_eq!(actions, vec![Action::Connect]);
}

#[test]
fn asleep_keyboard_wake_cycle_forces_keyframe_on_recovery() {
    // Running, then the keyboard falls asleep mid-stream.
    let (machine, _) = step(running(secs(120)), Event::SendFailed { now: ms(10_000) });
    assert!(matches!(machine, Machine::Unresponsive { failures: 1, .. }));
    // Ticks during the outage only render; the deadline passes and the
    // loop tries to reconnect.
    let (machine, actions) = step(machine, Event::Tick { now: ms(10_100) });
    assert_eq!(actions, vec![Action::RenderOnly]);
    let (machine, actions) = step(machine, Event::Tick { now: ms(10_250) });
    assert_eq!(machine, Machine::Connecting { attempt: 2 });
    assert_eq!(actions, vec![Action::Connect]);
    // A failed reconnect backs off further.
    let (machine, _) = step(machine, Event::ConnectFailed { now: ms(10_300) });
    assert_eq!(
        machine,
        Machine::Unresponsive {
            failures: 2,
            retry_at: ms(10_300) + ms(500),
        }
    );
    // The keyboard wakes: connected again, and the first frame out is
    // a keyframe because nothing is known any more about what it shows;
    // the battery is polled too, as on any connection.
    let (machine, actions) = step(machine, Event::Tick { now: ms(10_800) });
    assert_eq!(actions, vec![Action::Connect]);
    let (machine, actions) = step(machine, Event::Connected { now: ms(10_810) });
    assert_eq!(machine, running(ms(10_810) + BATTERY_POLL_INTERVAL));
    assert_eq!(actions, vec![Action::PollBattery, keyframe()]);
    // And steady ticks are deltas again, with no poll until the deadline.
    let (_, actions) = step(machine, Event::Tick { now: ms(10_845) });
    assert_eq!(actions, vec![delta()]);
}

#[test]
fn connected_while_unresponsive_recovers_with_keyframe_and_poll() {
    let waiting = Machine::Unresponsive {
        failures: 4,
        retry_at: ms(9000),
    };
    let (machine, actions) = step(waiting, Event::Connected { now: ms(9000) });
    assert_eq!(machine, running(ms(9000) + BATTERY_POLL_INTERVAL));
    assert_eq!(actions, vec![Action::PollBattery, keyframe()]);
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
    let machines = [
        Machine::Disconnected,
        Machine::Connecting { attempt: 2 },
        running(secs(60)),
        Machine::Unresponsive {
            failures: 1,
            retry_at: ms(100),
        },
    ];
    for machine in machines {
        let (next, actions) = step(machine, Event::Stop);
        assert_eq!(next, Machine::Stopped);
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
        let (machine, actions) = step(Machine::Stopped, event);
        assert_eq!(machine, Machine::Stopped);
        assert!(actions.is_empty());
    }
}

#[test]
fn redundant_events_do_not_disturb_running() {
    let run = running(secs(60));
    let (machine, actions) = step(run, Event::Start);
    assert_eq!(machine, run);
    assert!(actions.is_empty());
    let (machine, actions) = step(run, Event::Connected { now: ms(1) });
    assert_eq!(machine, run);
    assert!(actions.is_empty());
}

#[test]
fn failures_while_unresponsive_do_not_shorten_the_wait() {
    let waiting = Machine::Unresponsive {
        failures: 2,
        retry_at: ms(750),
    };
    let (machine, actions) = step(waiting, Event::SendFailed { now: ms(300) });
    assert_eq!(machine, waiting);
    assert!(actions.is_empty());
    let (machine, actions) = step(waiting, Event::ConnectFailed { now: ms(300) });
    assert_eq!(machine, waiting);
    assert!(actions.is_empty());
}

#[test]
fn connecting_waits_for_its_outcome() {
    let connecting = Machine::Connecting { attempt: 2 };
    let (machine, actions) = step(connecting, Event::Tick { now: ms(50) });
    assert_eq!(machine, connecting);
    assert!(actions.is_empty());
}
