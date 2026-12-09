//! The loop's modes as one explicit state machine.
//!
//! [`step`] is pure: it takes the current [`State`] and an [`Event`] and
//! returns the next state plus the [`Action`]s the loop thread should
//! perform. All I/O (opening the dongle, rendering, sending packets)
//! happens outside `step`, on the loop thread, in response to actions.
//!
//! The keyboard can sleep and drop its RF link, after which writes fail
//! or go nowhere. A send or connect failure therefore moves the machine
//! to [`State::Unresponsive`] with a backoff deadline; when the deadline
//! passes it tries to connect again, and a successful (re)connection
//! always forces a keyframe, because nothing is known any more about
//! what the keyboard shows.

use std::time::Duration;

/// First retry delay after a failure, in milliseconds. Each further
/// consecutive failure doubles it, up to [`MAX_BACKOFF`].
pub const BASE_BACKOFF: Duration = Duration::from_millis(250);
/// Longest delay between reconnect attempts.
pub const MAX_BACKOFF: Duration = Duration::from_secs(5);

/// The loop's mode. Variants carry only the data valid in them.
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

fn unresponsive(failures: u32, now: Duration) -> State {
    State::Unresponsive {
        failures,
        retry_at: now + backoff(failures),
    }
}

/// Advance the loop by one event. Pure: no I/O, no clock reads.
pub fn step(state: State, event: Event) -> (State, Vec<Action>) {
    use Event as E;
    use State as S;
    match (state, event) {
        (S::Stopped, _) => (S::Stopped, Vec::new()),
        (_, E::Stop) => (S::Stopped, vec![Action::Shutdown]),
        (S::Disconnected, E::Start | E::Tick { .. }) => {
            (S::Connecting { attempt: 1 }, vec![Action::Connect])
        }
        (S::Disconnected, E::Connected { .. }) => {
            (S::Running, vec![Action::RenderAndSend { keyframe: true }])
        }
        (S::Disconnected, E::ConnectFailed { .. } | E::SendFailed { .. }) => {
            (S::Disconnected, Vec::new())
        }
        (S::Connecting { .. }, E::Start | E::Tick { .. }) => (state, Vec::new()),
        (S::Connecting { .. }, E::Connected { .. }) => {
            (S::Running, vec![Action::RenderAndSend { keyframe: true }])
        }
        (S::Connecting { attempt }, E::ConnectFailed { now } | E::SendFailed { now }) => {
            (unresponsive(attempt, now), Vec::new())
        }
        (S::Running, E::Tick { .. }) => {
            (S::Running, vec![Action::RenderAndSend { keyframe: false }])
        }
        (S::Running, E::Start | E::Connected { .. }) => (S::Running, Vec::new()),
        (S::Running, E::ConnectFailed { now } | E::SendFailed { now }) => {
            (unresponsive(1, now), Vec::new())
        }
        (S::Unresponsive { failures, retry_at }, E::Tick { now }) if now >= retry_at => (
            S::Connecting {
                attempt: failures + 1,
            },
            vec![Action::Connect],
        ),
        (s @ S::Unresponsive { .. }, E::Tick { .. }) => (s, vec![Action::RenderOnly]),
        (S::Unresponsive { .. }, E::Connected { .. }) => {
            // Recovery from an outage: what the keyboard shows is unknown
            // again, so the first frame goes out as a keyframe.
            (S::Running, vec![Action::RenderAndSend { keyframe: true }])
        }
        (s @ S::Unresponsive { .. }, E::Start) => (s, Vec::new()),
        (s @ S::Unresponsive { .. }, E::ConnectFailed { .. } | E::SendFailed { .. }) => {
            (s, Vec::new())
        }
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
