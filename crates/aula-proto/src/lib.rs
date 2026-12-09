//! The AULA F75 wire protocol, without I/O.
//!
//! The 2.4G dongle (`3554:fa09`, interface 1, usage page `0xFF02`) carries
//! 20-byte packets under HID report `0x13`. See `docs/protocol/wireless.md`.
//!
//! The wired `258a:010c` board carries 520-byte feature reports `0x06`.
//! See `docs/protocol/wired.md` and the [`wired`] module.

mod config;
mod hello;
mod layout;
mod lighting;
mod model;
mod packet;
mod stream;
pub mod wired;

pub use config::config_query;
pub use config::config_write;
pub use config::reassemble_stream;
pub use hello::hello_query;
pub use hello::hello_ready;
pub use layout::F75_ANSI;
pub use layout::Key;
pub use layout::KeyId;
pub use layout::Knob;
pub use layout::Layout;
pub use lighting::Rgb;
pub use lighting::per_key;
pub use lighting::solid;
pub use model::Model;
pub use model::model_query;
pub use packet::Command;
pub use packet::PACKET_LEN;
pub use packet::PAYLOAD_LEN;
pub use packet::Packet;
pub use packet::ParseError;
pub use packet::REPORT_ID;
pub use stream::Frame;
pub use stream::Plan;
pub use stream::PlanKind;
pub use stream::Planner;
pub use wired::F75_LED_INDEX;
pub use wired::LedIndex;
pub use wired::WiredReport;
