use crate::packet::Command;
use crate::packet::PAYLOAD_LEN;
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

/// The `0x4a` status query: a read of the battery percent in
/// payload byte 0 of the reply (see [`Status`]). The request carries
/// no payload, like the online query.
pub fn status_query() -> Packet {
    Packet::new(Command::GetStatus, 1, 0, 0, &[])
}

/// The `0x07` online query: the first command the OEM software sends
/// after enumeration (capture). The request carries no payload. In the
/// captures its reply byte is `0x01` when the `0x0a` link-up event had
/// already arrived and `0x00` when it had not yet; what the byte means
/// beyond that correlation is unknown. See `docs/protocol/wireless.md`.
pub fn online_query() -> Packet {
    Packet::new(Command::Online, 1, 0, 0, &[])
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

    /// Reads the reply to [`online_query`]. `None` if the packet is not
    /// that reply (a reply carries one payload byte).
    pub fn from_packet(packet: &Packet) -> Option<Self> {
        if packet.command() != Command::Online || packet.byte4() != 1 {
            return None;
        }
        Some(Online::from_payload(&packet.payload()[..1]))
    }

    pub fn is_awake(self) -> bool {
        self == Online::Awake
    }
}

/// An unsolicited `0x0a` event from the keyboard. Parsed once, at the
/// packet boundary; the payload meanings are from the captures and the
/// third-party source (see `docs/protocol/wireless.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Payload `02 <online> ..`: the keyboard woke up or went to sleep.
    /// The second byte is the new online flag (`1` = awake). Captures
    /// show `02 01 00 00` (link up) arriving before or after the `0x07`
    /// online query.
    OnlineChanged { online: bool },
    /// Payload `05 <v> 01 00`: follows each model ID reply by about
    /// 2 ms. `<v>` ranged `0x53`..`0x5d` across the captures and is
    /// unexplained.
    ModelReply { value: u8 },
    /// Payload `07 00 00 00`: follows a `0x02` per-key colors write,
    /// sometimes repeated seconds later.
    ColorsWritten,
    /// Any other event payload, kept raw.
    Unknown([u8; PAYLOAD_LEN]),
}

impl Event {
    pub fn from_packet(packet: &Packet) -> Option<Self> {
        if packet.command() != Command::Event {
            return None;
        }
        let payload = *packet.payload();
        Some(match payload {
            [2, online, ..] => Event::OnlineChanged {
                online: online != 0,
            },
            [5, value, 1, 0, ..] => Event::ModelReply { value },
            [7, 0, 0, 0, ..] => Event::ColorsWritten,
            _ => Event::Unknown(payload),
        })
    }
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
