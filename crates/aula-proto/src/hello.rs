use crate::packet::Command;
use crate::packet::Packet;

/// The first command the OEM software sends after enumeration. The
/// request carries no payload. The reply carries one payload byte,
/// `0x01` when the keyboard link was already up and `0x00` when it was
/// not; both values are seen in captures. Meaning beyond that is
/// unknown.
pub fn hello_query() -> Packet {
    Packet::new(Command::Hello, 1, 0, 0, &[])
}

/// Reads the ready byte from a reply to [`hello_query`]. `None` if the
/// packet is not that reply.
pub fn hello_ready(reply: &Packet) -> Option<bool> {
    if reply.command() != Command::Hello || reply.byte4() != 1 {
        return None;
    }
    Some(reply.payload()[0] != 0)
}

#[cfg(test)]
#[path = "hello_tests.rs"]
mod tests;
