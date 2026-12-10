//! The runtime loop that streams lighting effects to a real AULA F75.
//!
//! One thread renders an [`aula_fx::Engine`] frame for the F75's
//! addressable keys every tick, plans the minimal `0x88` packets with
//! [`aula_proto::Planner`], and sends them to the 2.4G dongle with a
//! configurable inter-packet gap. Key presses and output-audio bands
//! are fed to the effect each tick.
//!
//! The loop's mode is one explicit [`State`] advanced by the pure
//! [`step`] function in [`state`]; this thread only executes the
//! returned [`Action`]s and feeds outcomes back as [`Event`]s. A
//! keyboard that falls asleep and drops its RF link lands the machine
//! in [`State::Unresponsive`] with exponential retry backoff, and the
//! recovery connection always forces a keyframe.
//!
//! [`EngineHandle::start`] is the entry point. The handle changes the
//! effect, parameters, brightness and streaming mode live (see
//! [`StreamingMode`]), reports [`State`],
//! [`Stats`] and the latest [`DeviceInfo`] (model, firmware, battery;
//! the battery is polled on connect and every minute while running),
//! and streams latest-wins [`FrameSnapshot`]s to preview subscribers
//! without ever blocking the loop. Dropping the handle stops the loop.

mod handle;
mod runner;
mod state;

pub use handle::Config;
pub use handle::DeviceInfo;
pub use handle::EngineHandle;
pub use handle::FrameSnapshot;
pub use handle::Stats;
pub use state::Action;
pub use state::Event;
pub use state::State;
pub use state::StreamingMode;
pub use state::backoff;
