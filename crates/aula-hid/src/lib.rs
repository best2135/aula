//! Linux hidraw transport for the AULA F75/F99 keyboards.
//!
//! Discovery scans `/sys/class/hidraw` for the dongle (`3554:fa09`,
//! vendor usage page `0xFF02`) and the wired keyboard (`258a:010c`,
//! usage page `0xFF00`). The dongle carries 20-byte packet I/O; the
//! wired keyboard carries 520-byte feature reports and both are
//! supported by [`Connection`].

mod connection;
mod descriptor;
mod device;
mod error;
mod feature;
mod transfer;
mod wired;

pub use connection::Connection;
pub use descriptor::usage_pages;
pub use device::DeviceInfo;
pub use device::FirmwareVersion;
pub use device::Transport;
pub use device::discover;
pub use device::find;
pub use device::find_transport;
pub use device::parse_hid_id;
pub use error::Error;
pub use transfer::DEFAULT_OVERALL_TIMEOUT;
pub use transfer::DEFAULT_PACKET_TIMEOUT;
