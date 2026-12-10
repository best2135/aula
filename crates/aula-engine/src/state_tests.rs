use std::time::Duration;

use crate::state::Action;
use crate::state::BATTERY_POLL_INTERVAL;
use crate::state::Event;
use crate::state::Machine;
use crate::state::State;
use crate::state::StreamingMode;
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

fn sends(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|action| matches!(action, Action::RenderAndSend { .. }))
}

fn disconnected() -> Machine {
    Machine::new(StreamingMode::Software)
}

fn connecting(attempt: u32) -> Machine {
    Machine::Connecting {
        attempt,
        streaming: StreamingMode::Software,
    }
}

fn running(next_battery_poll_at: Duration) -> Machine {
    Machine::Running {
        next_battery_poll_at,
        streaming: StreamingMode::Software,
        force_keyframe: false,
    }
}

fn running_onboard(next_battery_poll_at: Duration) -> Machine {
    Machine::Running {
        next_battery_poll_at,
        streaming: StreamingMode::Onboard,
        force_keyframe: false,
    }
}

fn running_armed(next_battery_poll_at: Duration) -> Machine {
    Machine::Running {
        next_battery_poll_at,
        streaming: StreamingMode::Software,
        force_keyframe: true,
    }
}

fn waiting(failures: u32, retry_at: Duration) -> Machine {
    Machine::Unresponsive {
        failures,
        retry_at,
        streaming: StreamingMode::Software,
    }
}

fn set_mode(mode: StreamingMode, now: Duration) -> Event {
    Event::SetStreamingMode { mode, now }
}

#[test]
fn start_from_disconnected_connects() {
    let (machine, actions) = step(disconnected(), Event::Start);
    assert_eq!(machine, connecting(1));
    assert_eq!(actions, vec![Action::Connect]);
}

#[test]
fn tick_from_disconnected_also_connects() {
    let (machine, actions) = step(disconnected(), Event::Tick { now: ms(10) });
    assert_eq!(machine, connecting(1));
    assert_eq!(actions, vec![Action::Connect]);
}

#[test]
fn connected_polls_battery_once_and_forces_a_keyframe() {
    let (machine, actions) = step(connecting(1), Event::Connected { now: ms(5) });
    assert_eq!(machine, running(ms(5) + BATTERY_POLL_INTERVAL));
    assert_eq!(actions, vec![Action::PollBattery, keyframe()]);
}

#[test]
fn connected_while_disconnected_also_polls_battery() {
    let (machine, actions) = step(disconnected(), Event::Connected { now: secs(2) });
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
    let (mut machine, actions) = step(connecting(1), Event::Connected { now: secs(0) });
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
fn default_streaming_is_software_and_new_machine_carries_the_given_mode() {
    assert_eq!(StreamingMode::default(), StreamingMode::Software);
    assert_eq!(
        disconnected(),
        Machine::Disconnected {
            streaming: StreamingMode::Software,
        }
    );
    let onboard = Machine::new(StreamingMode::Onboard);
    assert_eq!(
        onboard,
        Machine::Disconnected {
            streaming: StreamingMode::Onboard,
        }
    );
    assert_eq!(onboard.streaming(), StreamingMode::Onboard);
    assert_eq!(onboard.to_state(), State::Disconnected);
}

#[test]
fn onboard_connected_polls_battery_but_sends_nothing() {
    // (Re)connecting in onboard mode must not overwrite the
    // keyboard's on-board lighting with a keyframe: the battery is
    // polled, the frame renders for the preview only.
    let (machine, actions) = step(
        Machine::Connecting {
            attempt: 1,
            streaming: StreamingMode::Onboard,
        },
        Event::Connected { now: ms(5) },
    );
    assert_eq!(machine, running_onboard(ms(5) + BATTERY_POLL_INTERVAL));
    assert_eq!(actions, vec![Action::PollBattery, Action::RenderOnly]);
    assert!(!sends(&actions));
}

#[test]
fn onboard_connected_while_disconnected_also_sends_nothing() {
    let (machine, actions) = step(
        Machine::new(StreamingMode::Onboard),
        Event::Connected { now: secs(2) },
    );
    assert_eq!(machine, running_onboard(secs(62)));
    assert_eq!(actions, vec![Action::PollBattery, Action::RenderOnly]);
    assert!(!sends(&actions));
}

#[test]
fn onboard_tick_before_poll_deadline_renders_only_without_polling() {
    let (machine, actions) = step(running_onboard(secs(60)), Event::Tick { now: secs(59) });
    assert_eq!(machine, running_onboard(secs(60)));
    assert_eq!(actions, vec![Action::RenderOnly]);
    assert!(!sends(&actions));
}

#[test]
fn onboard_tick_at_poll_deadline_still_polls_and_reschedules() {
    // Onboard ticks keep the connection alive on the same schedule:
    // at the deadline the battery is polled, then only rendered.
    let (machine, actions) = step(running_onboard(secs(60)), Event::Tick { now: secs(60) });
    assert_eq!(machine, running_onboard(secs(120)));
    assert_eq!(actions, vec![Action::PollBattery, Action::RenderOnly]);
    assert!(!sends(&actions));
}

#[test]
fn onboard_running_polls_every_interval_and_never_sends() {
    // Connected at t=0 in onboard mode: poll at 0, then every 60 s,
    // and no tick in between (or at a poll) ever sends a frame.
    let (mut machine, actions) = step(
        Machine::Connecting {
            attempt: 1,
            streaming: StreamingMode::Onboard,
        },
        Event::Connected { now: secs(0) },
    );
    assert_eq!(actions, vec![Action::PollBattery, Action::RenderOnly]);
    assert!(!sends(&actions));
    for t in [1, 59, 60, 119, 120, 180, 239] {
        let (next, actions) = step(machine, Event::Tick { now: secs(t) });
        assert!(!sends(&actions), "onboard tick at {t}s sent a frame");
        if t % 60 == 0 {
            assert_eq!(
                actions,
                vec![Action::PollBattery, Action::RenderOnly],
                "at {t}s"
            );
            assert_eq!(next, running_onboard(secs(t + 60)));
        } else {
            assert_eq!(actions, vec![Action::RenderOnly], "at {t}s");
        }
        machine = next;
    }
    let (machine, actions) = step(machine, Event::Tick { now: secs(240) });
    assert_eq!(actions, vec![Action::PollBattery, Action::RenderOnly]);
    assert_eq!(machine, running_onboard(secs(300)));
}

#[test]
fn switching_onboard_to_software_while_running_forces_keyframe_on_next_tick() {
    let (machine, actions) = step(
        running_onboard(secs(60)),
        set_mode(StreamingMode::Software, secs(10)),
    );
    // The switch itself sends nothing; it arms the keyframe.
    assert_eq!(machine, running_armed(secs(60)));
    assert!(actions.is_empty());
    // Re-requesting the same mode keeps the armed keyframe.
    let (machine, actions) = step(machine, set_mode(StreamingMode::Software, secs(10)));
    assert_eq!(machine, running_armed(secs(60)));
    assert!(actions.is_empty());
    // The next tick pushes the full keyframe at once...
    let (machine, actions) = step(machine, Event::Tick { now: secs(11) });
    assert_eq!(actions, vec![keyframe()]);
    assert_eq!(machine, running(secs(60)));
    // ...and the tick after that is a plain delta again.
    let (machine, actions) = step(machine, Event::Tick { now: secs(12) });
    assert_eq!(actions, vec![delta()]);
    assert_eq!(machine, running(secs(60)));
}

#[test]
fn switching_onboard_to_software_at_poll_deadline_forces_keyframe_and_polls() {
    let (machine, _) = step(
        running_onboard(secs(60)),
        set_mode(StreamingMode::Software, secs(59)),
    );
    assert_eq!(machine, running_armed(secs(60)));
    let (machine, actions) = step(machine, Event::Tick { now: secs(60) });
    assert_eq!(actions, vec![Action::PollBattery, keyframe()]);
    assert_eq!(machine, running(secs(120)));
}

#[test]
fn switching_software_to_onboard_while_running_suppresses_sends_but_keeps_polling() {
    let (machine, actions) = step(
        running(secs(60)),
        set_mode(StreamingMode::Onboard, secs(10)),
    );
    assert_eq!(machine, running_onboard(secs(60)));
    assert!(actions.is_empty());
    let (machine, actions) = step(machine, Event::Tick { now: secs(11) });
    assert_eq!(machine, running_onboard(secs(60)));
    assert_eq!(actions, vec![Action::RenderOnly]);
    let (machine, actions) = step(machine, Event::Tick { now: secs(60) });
    assert_eq!(machine, running_onboard(secs(120)));
    assert_eq!(actions, vec![Action::PollBattery, Action::RenderOnly]);
    assert!(!sends(&actions));
}

#[test]
fn switching_back_to_onboard_before_the_tick_drops_the_armed_keyframe() {
    let (machine, _) = step(
        running_onboard(secs(60)),
        set_mode(StreamingMode::Software, secs(10)),
    );
    assert_eq!(machine, running_armed(secs(60)));
    let (machine, actions) = step(machine, set_mode(StreamingMode::Onboard, secs(10)));
    assert_eq!(machine, running_onboard(secs(60)));
    assert!(actions.is_empty());
    let (machine, actions) = step(machine, Event::Tick { now: secs(11) });
    assert_eq!(machine, running_onboard(secs(60)));
    assert_eq!(actions, vec![Action::RenderOnly]);
    assert!(!sends(&actions));
}

#[test]
fn redundant_streaming_mode_changes_do_nothing() {
    for machine in [running(secs(60)), running_onboard(secs(60))] {
        let (next, actions) = step(machine, set_mode(machine.streaming(), secs(10)));
        assert_eq!(next, machine);
        assert!(actions.is_empty());
    }
}

#[test]
fn streaming_mode_change_while_disconnected_and_connecting_reaches_running() {
    // Changed before start: the new mode is carried into connecting.
    let (machine, actions) = step(disconnected(), set_mode(StreamingMode::Onboard, secs(1)));
    assert_eq!(
        machine,
        Machine::Disconnected {
            streaming: StreamingMode::Onboard,
        }
    );
    assert!(actions.is_empty());
    let (machine, actions) = step(machine, Event::Start);
    assert_eq!(
        machine,
        Machine::Connecting {
            attempt: 1,
            streaming: StreamingMode::Onboard,
        }
    );
    assert_eq!(actions, vec![Action::Connect]);
    // Changed again while connecting: running inherits the latest.
    let (machine, actions) = step(machine, set_mode(StreamingMode::Software, secs(2)));
    assert_eq!(machine, connecting(1));
    assert!(actions.is_empty());
    let (machine, actions) = step(machine, Event::Connected { now: secs(3) });
    assert_eq!(machine, running(secs(63)));
    assert_eq!(actions, vec![Action::PollBattery, keyframe()]);
}

#[test]
fn onboard_mode_survives_an_unresponsive_reconnect_cycle_without_sending() {
    let (machine, _) = step(
        running_onboard(secs(120)),
        Event::SendFailed { now: secs(10) },
    );
    assert_eq!(
        machine,
        Machine::Unresponsive {
            failures: 1,
            retry_at: secs(10) + ms(250),
            streaming: StreamingMode::Onboard,
        }
    );
    let (machine, actions) = step(
        machine,
        Event::Tick {
            now: secs(10) + ms(100),
        },
    );
    assert_eq!(actions, vec![Action::RenderOnly]);
    let (machine, actions) = step(
        machine,
        Event::Tick {
            now: secs(10) + ms(250),
        },
    );
    assert_eq!(
        machine,
        Machine::Connecting {
            attempt: 2,
            streaming: StreamingMode::Onboard,
        }
    );
    assert_eq!(actions, vec![Action::Connect]);
    // Recovery polls the battery afresh, as on any connection, but in
    // onboard mode it still sends no keyframe over the on-board mode.
    let (machine, actions) = step(machine, Event::Connected { now: secs(11) });
    assert_eq!(machine, running_onboard(secs(71)));
    assert_eq!(actions, vec![Action::PollBattery, Action::RenderOnly]);
    assert!(!sends(&actions));
}

#[test]
fn switching_to_software_while_unresponsive_reconnects_with_a_keyframe() {
    let waiting_onboard = Machine::Unresponsive {
        failures: 2,
        retry_at: ms(500),
        streaming: StreamingMode::Onboard,
    };
    let (machine, actions) = step(waiting_onboard, set_mode(StreamingMode::Software, ms(100)));
    assert_eq!(machine, waiting(2, ms(500)));
    assert!(actions.is_empty());
    let (machine, actions) = step(machine, Event::Connected { now: ms(500) });
    assert_eq!(machine, running(ms(500) + BATTERY_POLL_INTERVAL));
    assert_eq!(actions, vec![Action::PollBattery, keyframe()]);
}

#[test]
fn machine_projects_to_the_public_state() {
    assert_eq!(disconnected().to_state(), State::Disconnected);
    assert_eq!(
        Machine::new(StreamingMode::Onboard).to_state(),
        State::Disconnected
    );
    assert_eq!(connecting(2).to_state(), State::Connecting { attempt: 2 });
    assert_eq!(running(secs(60)).to_state(), State::Running);
    // The streaming mode has no public projection: onboard running is
    // still the unit State::Running existing consumers match on.
    assert_eq!(running_onboard(secs(60)).to_state(), State::Running);
    assert_eq!(running_armed(secs(60)).to_state(), State::Running);
    let waiting = waiting(3, secs(9));
    assert_eq!(
        waiting.to_state(),
        State::Unresponsive {
            failures: 3,
            retry_at: secs(9)
        }
    );
    assert_eq!(
        Machine::Stopped {
            streaming: StreamingMode::Software,
        }
        .to_state(),
        State::Stopped
    );
}

#[test]
fn connect_failure_enters_unresponsive_with_first_backoff() {
    let (machine, actions) = step(connecting(1), Event::ConnectFailed { now: ms(100) });
    assert_eq!(
        machine,
        Machine::Unresponsive {
            failures: 1,
            retry_at: ms(100) + ms(250),
            streaming: StreamingMode::Software,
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
            streaming: StreamingMode::Software,
        }
    );
    assert!(actions.is_empty());
}

#[test]
fn send_failure_while_connecting_counts_as_failed_attempt() {
    let (machine, _) = step(connecting(3), Event::SendFailed { now: ms(0) });
    assert_eq!(
        machine,
        Machine::Unresponsive {
            failures: 3,
            retry_at: ms(0) + ms(1000),
            streaming: StreamingMode::Software,
        }
    );
}

#[test]
fn tick_before_retry_only_renders_for_preview() {
    let waiting = waiting(2, ms(500));
    let (machine, actions) = step(waiting, Event::Tick { now: ms(499) });
    assert_eq!(machine, waiting);
    assert_eq!(actions, vec![Action::RenderOnly]);
}

#[test]
fn tick_at_retry_deadline_reconnects_with_next_attempt() {
    let waiting = waiting(2, ms(500));
    let (machine, actions) = step(waiting, Event::Tick { now: ms(500) });
    assert_eq!(machine, connecting(3));
    assert_eq!(actions, vec![Action::Connect]);
}

#[test]
fn asleep_keyboard_wake_cycle_forces_keyframe_on_recovery() {
    // Running, then the keyboard falls asleep mid-stream.
    let (machine, _) = step(running(secs(120)), Event::SendFailed { now: ms(10_000) });
    assert_eq!(machine, waiting(1, ms(10_250)));
    // Ticks during the outage only render; the deadline passes and the
    // loop tries to reconnect.
    let (machine, actions) = step(machine, Event::Tick { now: ms(10_100) });
    assert_eq!(actions, vec![Action::RenderOnly]);
    let (machine, actions) = step(machine, Event::Tick { now: ms(10_250) });
    assert_eq!(machine, connecting(2));
    assert_eq!(actions, vec![Action::Connect]);
    // A failed reconnect backs off further.
    let (machine, _) = step(machine, Event::ConnectFailed { now: ms(10_300) });
    assert_eq!(machine, waiting(2, ms(10_300) + ms(500)));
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
    let waiting = waiting(4, ms(9000));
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
        disconnected(),
        Machine::new(StreamingMode::Onboard),
        connecting(2),
        running(secs(60)),
        running_onboard(secs(60)),
        running_armed(secs(60)),
        waiting(1, ms(100)),
    ];
    for machine in machines {
        let streaming = machine.streaming();
        let (next, actions) = step(machine, Event::Stop);
        assert_eq!(next, Machine::Stopped { streaming }, "from {machine:?}");
        assert_eq!(actions, vec![Action::Shutdown]);
    }
}

#[test]
fn stopped_absorbs_every_event() {
    let stopped = Machine::Stopped {
        streaming: StreamingMode::Onboard,
    };
    let events = [
        Event::Start,
        Event::Tick { now: ms(1) },
        Event::Connected { now: ms(1) },
        Event::ConnectFailed { now: ms(1) },
        Event::SendFailed { now: ms(1) },
        set_mode(StreamingMode::Software, ms(1)),
        Event::Stop,
    ];
    for event in events {
        // Stop on a stopped machine is absorbed with no actions too:
        // the stopped arm wins over the stop arm.
        let (machine, actions) = step(stopped, event);
        assert_eq!(machine, stopped);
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
    let waiting = waiting(2, ms(750));
    let (machine, actions) = step(waiting, Event::SendFailed { now: ms(300) });
    assert_eq!(machine, waiting);
    assert!(actions.is_empty());
    let (machine, actions) = step(waiting, Event::ConnectFailed { now: ms(300) });
    assert_eq!(machine, waiting);
    assert!(actions.is_empty());
}

#[test]
fn connecting_waits_for_its_outcome() {
    let connecting = connecting(2);
    let (machine, actions) = step(connecting, Event::Tick { now: ms(50) });
    assert_eq!(machine, connecting);
    assert!(actions.is_empty());
}
