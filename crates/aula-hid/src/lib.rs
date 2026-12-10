//! Linux hidraw transport for the AULA F75/F99 keyboards.
//!
//! Discovery scans `/sys/class/hidraw` for the dongle (`3554:fa09`,
//! vendor usage page `0xFF02`) and the wired keyboard (`258a:010c`,
//! usage page `0xFF00`). Only the dongle carries packet I/O so far;
//! wired devices are discovered but opening one is unsupported.

mod connection;
mod descriptor;
mod device;
mod error;
mod transfer;

pub use connection::Connection;
pub use descriptor::usage_pages;
pub use device::DeviceInfo;
pub use device::FirmwareVersion;
pub use device::Transport;
pub use device::discover;
pub use device::find;
pub use device::parse_hid_id;
pub use error::Error;
pub use transfer::DEFAULT_OVERALL_TIMEOUT;
pub use transfer::DEFAULT_PACKET_TIMEOUT;
