use crate::packet::Command;
use crate::packet::Packet;

/// Decoded `0x4a` status reply. Byte 0 is the battery percentage
/// (valid up to 100); byte 1 is present in replies but unexplained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub battery_percent: u8,
    /// Second payload byte, unexplained.
    pub second: u8,
}

impl Status {
    /// Parses a reassembled status payload. `None` when empty or when
    /// the battery byte exceeds 100 (the source ignores such replies).
    pub fn from_payload(payload: &[u8]) -> Option<Self> {
        let battery = *payload.first()?;
        if battery > 100 {
            return None;
        }
        Some(Status {
            battery_percent: battery,
            second: payload.get(1).copied().unwrap_or(0),
        })
    }

    pub fn from_packet(packet: &Packet) -> Option<Self> {
        if packet.command() != Command::GetStatus {
            return None;
        }
        let len = (packet.byte4() & 0x0f) as usize;
        Status::from_payload(&packet.payload()[..len.min(2)])
    }
}

/// Whether the keyboard is awake, from a `0x07` online reply.
/// The payload byte `1` means awake; anything else means asleep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Online {
    Awake,
    Asleep,
}

impl Online {
    pub fn from_payload(payload: &[u8]) -> Self {
        match payload.first() {
            Some(1) => Online::Awake,
            _ => Online::Asleep,
        }
    }

    pub fn from_packet(packet: &Packet) -> Option<Self> {
        if packet.command() != Command::Hello {
            return None;
        }
        Some(Online::from_payload(&packet.payload()[..1]))
    }

    pub fn is_awake(self) -> bool {
        self == Online::Awake
    }
}

/// An unsolicited `0x0a` event from the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Byte 5 = 2: the keyboard woke up or went to sleep. Byte 6 is
    /// the new online flag (1 = awake).
    OnlineChanged { online: bool },
    /// Any other event packet, kept raw (payload bytes 5..19 area:
    /// payload indices 0 and 1 are the event sub-mode and its value).
    Other { sub: u8, value: u8 },
}

impl Event {
    pub fn from_packet(packet: &Packet) -> Option<Self> {
        if packet.command() != Command::Event {
            return None;
        }
        let payload = packet.payload();
        Some(if payload[0] == 2 {
            Event::OnlineChanged {
                online: payload[1] != 0,
            }
        } else {
            Event::Other {
                sub: payload[0],
                value: payload[1],
            }
        })
    }
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
