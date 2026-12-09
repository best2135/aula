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

use std::time::Duration;

/// First retry delay after a failure, in milliseconds. Each further
/// consecutive failure doubles it, up to [`MAX_BACKOFF`].
pub const BASE_BACKOFF: Duration = Duration::from_millis(250);
/// Longest delay between reconnect attempts.
pub const MAX_BACKOFF: Duration = Duration::from_secs(5);
/// How often the battery is polled while running. The first poll is
/// immediate on (re)connection; this interval schedules the rest.
pub const BATTERY_POLL_INTERVAL: Duration = Duration::from_secs(60);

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
    /// Connected: ticks render a frame and stream its packets.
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

/// The machine [`step`] advances: [`State`] plus the battery-poll
/// deadline valid while running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Machine {
    Disconnected,
    Connecting {
        attempt: u32,
    },
    Running {
        /// Loop-clock time of the next battery poll.
        next_battery_poll_at: Duration,
    },
    Unresponsive {
        failures: u32,
        retry_at: Duration,
    },
    Stopped,
}

impl Machine {
    /// The handle-facing mode: the poll deadline is loop-internal, so
    /// every running machine projects to [`State::Running`].
    pub(crate) fn to_state(self) -> State {
        match self {
            Machine::Disconnected => State::Disconnected,
            Machine::Connecting { attempt } => State::Connecting { attempt },
            Machine::Running { .. } => State::Running,
            Machine::Unresponsive { failures, retry_at } => {
                State::Unresponsive { failures, retry_at }
            }
            Machine::Stopped => State::Stopped,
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
    /// the planner is told to resend the whole frame.
    RenderAndSend {
        /// Force a full resend instead of a delta.
        keyframe: bool,
    },
    /// Render a frame and publish it to subscribers, but send nothing.
    /// Used while waiting out a retry backoff, so the on-screen preview
    /// keeps animating while the keyboard is unreachable.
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

fn unresponsive(failures: u32, now: Duration) -> Machine {
    Machine::Unresponsive {
        failures,
        retry_at: now + backoff(failures),
    }
}

/// The running machine just after a (re)connection at `now`: poll the
/// battery now, and schedule the next poll one interval out.
fn just_connected(now: Duration) -> Machine {
    Machine::Running {
        next_battery_poll_at: now + BATTERY_POLL_INTERVAL,
    }
}

/// Advance the loop by one event. Pure: no I/O, no clock reads.
pub(crate) fn step(machine: Machine, event: Event) -> (Machine, Vec<Action>) {
    use Event as E;
    use Machine as M;
    match (machine, event) {
        (M::Stopped, _) => (M::Stopped, Vec::new()),
        (_, E::Stop) => (M::Stopped, vec![Action::Shutdown]),
        (M::Disconnected, E::Start | E::Tick { .. }) => {
            (M::Connecting { attempt: 1 }, vec![Action::Connect])
        }
        (M::Disconnected, E::Connected { now }) => (
            just_connected(now),
            vec![
                Action::PollBattery,
                Action::RenderAndSend { keyframe: true },
            ],
        ),
        (M::Disconnected, E::ConnectFailed { .. } | E::SendFailed { .. }) => {
            (M::Disconnected, Vec::new())
        }
        (M::Connecting { .. }, E::Start | E::Tick { .. }) => (machine, Vec::new()),
        (M::Connecting { .. }, E::Connected { now }) => (
            just_connected(now),
            vec![
                Action::PollBattery,
                Action::RenderAndSend { keyframe: true },
            ],
        ),
        (M::Connecting { attempt }, E::ConnectFailed { now } | E::SendFailed { now }) => {
            (unresponsive(attempt, now), Vec::new())
        }
        (
            M::Running {
                next_battery_poll_at,
            },
            E::Tick { now },
        ) if now >= next_battery_poll_at => (
            Machine::Running {
                next_battery_poll_at: now + BATTERY_POLL_INTERVAL,
            },
            vec![
                Action::PollBattery,
                Action::RenderAndSend { keyframe: false },
            ],
        ),
        (m @ M::Running { .. }, E::Tick { .. }) => {
            (m, vec![Action::RenderAndSend { keyframe: false }])
        }
        (m @ M::Running { .. }, E::Start | E::Connected { .. }) => (m, Vec::new()),
        (M::Running { .. }, E::ConnectFailed { now } | E::SendFailed { now }) => {
            (unresponsive(1, now), Vec::new())
        }
        (M::Unresponsive { failures, retry_at }, E::Tick { now }) if now >= retry_at => (
            M::Connecting {
                attempt: failures + 1,
            },
            vec![Action::Connect],
        ),
        (m @ M::Unresponsive { .. }, E::Tick { .. }) => (m, vec![Action::RenderOnly]),
        (M::Unresponsive { .. }, E::Connected { now }) => {
            // Recovery from an outage: what the keyboard shows is unknown
            // again, so the first frame goes out as a keyframe (and the
            // battery is polled afresh, as on any connection).
            (
                just_connected(now),
                vec![
                    Action::PollBattery,
                    Action::RenderAndSend { keyframe: true },
                ],
            )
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
