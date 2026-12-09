//! The AULA F75 wire protocol, without I/O.
//!
//! The 2.4G dongle (`3554:fa09`, interface 1, usage page `0xFF02`) carries
//! 20-byte packets under HID report `0x13`. See `docs/protocol/wireless.md`.

mod config;
mod hello;
mod lighting;
mod model;
mod packet;

pub use config::config_query;
pub use config::config_write;
pub use config::reassemble_stream;
pub use hello::hello_query;
pub use hello::hello_ready;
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
