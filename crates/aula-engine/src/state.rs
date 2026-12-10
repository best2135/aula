//! The loop's modes as one explicit state machine.
//!
//! [`step`] is pure: it takes the current machine state and an
//! [`Event`] and returns the next state plus the [`Action`]s the loop
//! thread should perform. All I/O (opening the dongle, rendering,
//! sending packets, polling the battery) happens outside `step`, on
//! the loop thread, in response to actions.
//!
//! The keyboard can sleep and drop its RF link, after which writes fail
//! or go nowhere. A send or connect failure therefore moves the machine
//! to [`Machine::Unresponsive`] with a backoff deadline; when the deadline
//! passes it tries to connect again, and a successful (re)connection
//! always forces a keyframe, because nothing is known any more about
//! what the keyboard shows. A (re)connection also polls the battery
//! once, and then again every [`BATTERY_POLL_INTERVAL`] while running.
//!
//! The machine is internal; the handle-facing [`State`] is its
//! projection ([`Machine::to_state`]). They differ only in
//! [`Machine::Running`], which carries the next battery-poll deadline
//! that the unit [`State::Running`] has no room for: existing consumers
//! match on `State::Running`, so the deadline lives in the machine the
//! loop thread actually advances.
//!
//! Whether ticks stream frames to the keyboard at all is part of the
//! machine too ([`StreamingMode`]). In [`StreamingMode::Software`]
//! ticks send their frames. In [`StreamingMode::Onboard`] ticks only
//! render for the preview, so the keyboard's on-board lighting is
//! never overwritten by `0x88` packets, while connecting, preview
//! upkeep and the periodic battery poll continue unchanged. Switching
//! back to software while running arms a forced keyframe for the next
//! tick, so a full frame replaces whatever the keyboard now shows.

use std::time::Duration;

/// First retry delay after a failure, in milliseconds. Each further
/// consecutive failure doubles it, up to [`MAX_BACKOFF`].
pub const BASE_BACKOFF: Duration = Duration::from_millis(250);
/// Longest delay between reconnect attempts.
pub const MAX_BACKOFF: Duration = Duration::from_secs(5);
/// How often the battery is polled while running. The first poll is
/// immediate on (re)connection; this interval schedules the rest.
pub const BATTERY_POLL_INTERVAL: Duration = Duration::from_secs(60);

/// Whether rendered frames are streamed to the keyboard, or the
/// keyboard's own on-board lighting is left in charge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StreamingMode {
    /// Each rendered frame is planned and sent to the keyboard as
    /// `0x88` packets.
    #[default]
    Software,
    /// No frame packets are sent, so the keyboard's on-board lighting
    /// keeps running. The loop still connects, renders frames for
    /// preview subscribers and polls the battery.
    Onboard,
}

/// The loop's mode, as reported to the handle and the UI. Variants
/// carry only the data valid in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Never started (or not started yet). The next start or tick begins
    /// connecting.
    Disconnected,
    /// A connection attempt is in flight or due. `attempt` counts
    /// consecutive failed attempts so far, starting at 1.
    Connecting {
        /// Consecutive attempts made without a success yet.
        attempt: u32,
    },
    /// Connected: ticks render a frame and stream its packets. In
    /// [`StreamingMode::Onboard`] they render only and stream nothing.
    Running,
    /// The keyboard is unreachable (asleep, RF link down, dongle gone).
    /// Ticks before `retry_at` only render for the preview; at or after
    /// it, the loop tries to connect again.
    Unresponsive {
        /// Consecutive failures since the last success.
        failures: u32,
        /// Earliest time (loop clock) of the next reconnect attempt.
        retry_at: Duration,
    },
    /// Terminal: the loop thread has been asked to stop and has exited
    /// its work cycle. Absorbs every event.
    Stopped,
}

/// The machine [`step`] advances: [`State`] plus the loop-internal
/// data the projection has no room for: the battery-poll deadline
/// valid while running, the [`StreamingMode`], and a keyframe armed
/// by switching back to software streaming. The streaming mode is
/// carried by every phase so a change made while disconnected,
/// connecting or waiting out a retry survives into the next running
/// phase instead of being lost at the transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Machine {
    Disconnected {
        streaming: StreamingMode,
    },
    Connecting {
        attempt: u32,
        streaming: StreamingMode,
    },
    Running {
        /// Loop-clock time of the next battery poll.
        next_battery_poll_at: Duration,
        streaming: StreamingMode,
        /// Send the next tick's frame as a full keyframe. Armed when
        /// switching from onboard back to software while running and
        /// cleared by the tick that consumes it. Cleared again when
        /// switching to onboard, so a pending keyframe never sends.
        force_keyframe: bool,
    },
    Unresponsive {
        failures: u32,
        retry_at: Duration,
        streaming: StreamingMode,
    },
    Stopped {
        streaming: StreamingMode,
    },
}

impl Machine {
    /// A machine that has not started, in the given streaming mode.
    pub(crate) fn new(streaming: StreamingMode) -> Machine {
        Machine::Disconnected { streaming }
    }

    /// The streaming mode currently carried, in any phase.
    pub(crate) fn streaming(self) -> StreamingMode {
        match self {
            Machine::Disconnected { streaming }
            | Machine::Connecting { streaming, .. }
            | Machine::Running { streaming, .. }
            | Machine::Unresponsive { streaming, .. }
            | Machine::Stopped { streaming } => streaming,
        }
    }

    /// The same machine in a new streaming mode, all other data
    /// preserved. Switching onboard to software while running arms
    /// `force_keyframe` for the next tick; switching to onboard drops
    /// any armed keyframe. A redundant change to the current mode
    /// preserves an armed keyframe.
    pub(crate) fn with_streaming(self, mode: StreamingMode) -> Machine {
        let force_keyframe = match (self, mode) {
            (
                Machine::Running {
                    streaming: StreamingMode::Onboard,
                    ..
                },
                StreamingMode::Software,
            ) => true,
            (Machine::Running { force_keyframe, .. }, StreamingMode::Software) => force_keyframe,
            (Machine::Running { .. }, StreamingMode::Onboard) => false,
            _ => false,
        };
        match self {
            Machine::Disconnected { .. } => Machine::Disconnected { streaming: mode },
            Machine::Connecting { attempt, .. } => Machine::Connecting {
                attempt,
                streaming: mode,
            },
            Machine::Running {
                next_battery_poll_at,
                ..
            } => Machine::Running {
                next_battery_poll_at,
                streaming: mode,
                force_keyframe,
            },
            Machine::Unresponsive {
                failures, retry_at, ..
            } => Machine::Unresponsive {
                failures,
                retry_at,
                streaming: mode,
            },
            Machine::Stopped { .. } => Machine::Stopped { streaming: mode },
        }
    }

    /// The handle-facing mode: the poll deadline is loop-internal, so
    /// every running machine projects to [`State::Running`].
    pub(crate) fn to_state(self) -> State {
        match self {
            Machine::Disconnected { .. } => State::Disconnected,
            Machine::Connecting { attempt, .. } => State::Connecting { attempt },
            Machine::Running { .. } => State::Running,
            Machine::Unresponsive {
                failures, retry_at, ..
            } => State::Unresponsive { failures, retry_at },
            Machine::Stopped { .. } => State::Stopped,
        }
    }
}

/// What happened, as fed into [`step`] by the loop thread. Times are on
/// the loop's own clock (`Duration` since the loop started); only
/// differences between calls matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The loop thread started.
    Start,
    /// The loop was asked to stop (handle dropped or explicit stop).
    Stop,
    /// One frame interval elapsed.
    Tick {
        /// Loop-clock time of this tick.
        now: Duration,
    },
    /// Opening the dongle succeeded.
    Connected {
        /// Loop-clock time of the success.
        now: Duration,
    },
    /// Opening the dongle failed (not found, permission, I/O).
    ConnectFailed {
        /// Loop-clock time of the failure.
        now: Duration,
    },
    /// Sending a packet failed. The keyboard may have fallen asleep.
    SendFailed {
        /// Loop-clock time of the failure.
        now: Duration,
    },
    /// Change whether ticks stream frames to the keyboard or leave
    /// its on-board lighting in charge. While running, switching
    /// from onboard back to software arms a forced keyframe for the
    /// next tick.
    SetStreamingMode {
        /// The mode to switch to.
        mode: StreamingMode,
        /// Loop-clock time of the change.
        now: Duration,
    },
}

/// What the loop thread should do after a [`step`]. Returned as data,
/// never performed by `step` itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Discover and open the dongle, then feed `Connected` or
    /// `ConnectFailed` back into [`step`].
    Connect,
    /// Query the `0x4a` status reply and record the battery percent
    /// (and, until known, the model). Best-effort: a failure keeps the
    /// last known values and does not change the machine.
    PollBattery,
    /// Render a frame, plan its packets, send them. With `keyframe`,
    /// the planner is told to resend the whole frame. Only emitted in
    /// [`StreamingMode::Software`]; onboard mode never sends `0x88`.
    RenderAndSend {
        /// Force a full resend instead of a delta.
        keyframe: bool,
    },
    /// Render a frame and publish it to subscribers, but send nothing.
    /// Used while waiting out a retry backoff, so the on-screen preview
    /// keeps animating while the keyboard is unreachable, and in
    /// [`StreamingMode::Onboard`], so the keyboard's on-board lighting
    /// is left in charge while the preview keeps animating.
    RenderOnly,
    /// End the loop thread.
    Shutdown,
}

/// Delay before the next attempt after `attempts` consecutive failures:
/// [`BASE_BACKOFF`] doubling per failure, capped at [`MAX_BACKOFF`].
/// `attempts == 0` counts as one failure.
pub fn backoff(attempts: u32) -> Duration {
    let failures = attempts.max(1);
    let doublings = (failures - 1).min(16);
    (BASE_BACKOFF * (1u32 << doublings)).min(MAX_BACKOFF)
}

fn unresponsive(streaming: StreamingMode, failures: u32, now: Duration) -> Machine {
    Machine::Unresponsive {
        failures,
        retry_at: now + backoff(failures),
        streaming,
    }
}

/// The running machine just after a (re)connection at `now`: poll the
/// battery now, and schedule the next poll one interval out.
fn just_connected(streaming: StreamingMode, now: Duration) -> Machine {
    Machine::Running {
        next_battery_poll_at: now + BATTERY_POLL_INTERVAL,
        streaming,
        force_keyframe: false,
    }
}

/// What a (re)connection does first: poll the battery, then, in
/// software mode, send a keyframe because nothing is known any more
/// about what the keyboard shows. In onboard mode nothing is sent:
/// the keyboard's own lighting is in charge, so (re)connecting must
/// not overwrite it with a frame of ours.
fn connected_actions(streaming: StreamingMode) -> Vec<Action> {
    match streaming {
        StreamingMode::Software => vec![
            Action::PollBattery,
            Action::RenderAndSend { keyframe: true },
        ],
        StreamingMode::Onboard => vec![Action::PollBattery, Action::RenderOnly],
    }
}

/// Advance the loop by one event. Pure: no I/O, no clock reads.
pub(crate) fn step(machine: Machine, event: Event) -> (Machine, Vec<Action>) {
    use Event as E;
    use Machine as M;
    match (machine, event) {
        (M::Stopped { .. }, _) => (machine, Vec::new()),
        (_, E::Stop) => (
            M::Stopped {
                streaming: machine.streaming(),
            },
            vec![Action::Shutdown],
        ),
        (_, E::SetStreamingMode { mode, .. }) => (machine.with_streaming(mode), Vec::new()),
        (M::Disconnected { streaming }, E::Start | E::Tick { .. }) => (
            M::Connecting {
                attempt: 1,
                streaming,
            },
            vec![Action::Connect],
        ),
        (M::Disconnected { streaming }, E::Connected { now }) => {
            (just_connected(streaming, now), connected_actions(streaming))
        }
        (m @ M::Disconnected { .. }, E::ConnectFailed { .. } | E::SendFailed { .. }) => {
            (m, Vec::new())
        }
        (m @ M::Connecting { .. }, E::Start | E::Tick { .. }) => (m, Vec::new()),
        (M::Connecting { streaming, .. }, E::Connected { now }) => {
            (just_connected(streaming, now), connected_actions(streaming))
        }
        (
            M::Connecting {
                attempt, streaming, ..
            },
            E::ConnectFailed { now } | E::SendFailed { now },
        ) => (unresponsive(streaming, attempt, now), Vec::new()),
        (
            M::Running {
                next_battery_poll_at,
                streaming,
                force_keyframe,
            },
            E::Tick { now },
        ) => {
            // Every running tick keeps the connection breathing on the
            // same schedule in both modes: the battery is polled at
            // its deadline, exactly one interval out from the tick
            // that polls. Only the frame differs: software mode sends
            // it (as a keyframe when one was armed by switching back
            // from onboard), onboard mode renders for the preview
            // only and sends no `0x88` packets at all.
            let poll_due = now >= next_battery_poll_at;
            let mut actions = Vec::new();
            if poll_due {
                actions.push(Action::PollBattery);
            }
            match streaming {
                StreamingMode::Software => {
                    actions.push(Action::RenderAndSend {
                        keyframe: force_keyframe,
                    });
                }
                StreamingMode::Onboard => actions.push(Action::RenderOnly),
            }
            (
                Machine::Running {
                    next_battery_poll_at: if poll_due {
                        now + BATTERY_POLL_INTERVAL
                    } else {
                        next_battery_poll_at
                    },
                    streaming,
                    force_keyframe: false,
                },
                actions,
            )
        }
        (m @ M::Running { .. }, E::Start | E::Connected { .. }) => (m, Vec::new()),
        (M::Running { streaming, .. }, E::ConnectFailed { now } | E::SendFailed { now }) => {
            (unresponsive(streaming, 1, now), Vec::new())
        }
        (
            M::Unresponsive {
                failures,
                retry_at,
                streaming,
            },
            E::Tick { now },
        ) if now >= retry_at => (
            M::Connecting {
                attempt: failures + 1,
                streaming,
            },
            vec![Action::Connect],
        ),
        (m @ M::Unresponsive { .. }, E::Tick { .. }) => (m, vec![Action::RenderOnly]),
        (M::Unresponsive { streaming, .. }, E::Connected { now }) => {
            // Recovery from an outage: what the keyboard shows is unknown
            // again, so in software mode the first frame goes out as a
            // keyframe (and the battery is polled afresh, as on any
            // connection). In onboard mode the poll still happens, but
            // nothing is sent over the keyboard's own lighting.
            (just_connected(streaming, now), connected_actions(streaming))
        }
        (m @ M::Unresponsive { .. }, E::Start) => (m, Vec::new()),
        (m @ M::Unresponsive { .. }, E::ConnectFailed { .. } | E::SendFailed { .. }) => {
            (m, Vec::new())
        }
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
