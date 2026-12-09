use crate::packet::Command;
use crate::packet::PAYLOAD_LEN;
use crate::packet::Packet;

/// Sub-mode nibble for a per-key color stream.
const PER_KEY: u8 = 0x10;
/// Sub-mode nibble for one color on the whole keyboard.
const SOLID: u8 = 0x20;
/// A per-key group's key count is one byte.
const MAX_GROUP: usize = u8::MAX as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb { r, g, b }
    }
}

/// One color on every key.
pub fn solid(c: Rgb) -> Packet {
    Packet::new(Command::Lighting, 1, 0, SOLID | 3, &[c.r, c.g, c.b])
}

/// Per-key colors. Each group is a color and the LED indexes that take
/// it (not HID usage IDs; on the F99, U is index 44).
///
/// The groups are serialized as `R G B count key..` and the stream is cut into
/// 14-byte packets. A group with more than 255 keys is split.
pub fn per_key<'a>(groups: impl IntoIterator<Item = (Rgb, &'a [u8])>) -> Vec<Packet> {
    let mut stream = Vec::new();
    for (c, keys) in groups {
        for chunk in keys.chunks(MAX_GROUP) {
            stream.extend_from_slice(&[c.r, c.g, c.b, chunk.len() as u8]);
            stream.extend_from_slice(chunk);
        }
    }
    let chunks: Vec<&[u8]> = stream.chunks(PAYLOAD_LEN).collect();
    let total = chunks.len() as u8;
    chunks
        .iter()
        .enumerate()
        .map(|(i, p)| {
            Packet::new(
                Command::Lighting,
                total,
                i as u8,
                PER_KEY | p.len() as u8,
                p,
            )
        })
        .collect()
}

#[cfg(test)]
#[path = "lighting_tests.rs"]
mod tests;
