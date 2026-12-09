use crate::packet::Command;
use crate::packet::PAYLOAD_LEN;
use crate::packet::Packet;

/// The empty packet that asks the keyboard for its configuration
/// stream. The answer is a multi-packet stream under the same
/// command, 128 bytes in the captures, ending in `5a a5`.
pub fn config_query() -> Packet {
    Packet::new(Command::ConfigRead, 1, 0, 0, &[])
}

/// Writes a byte stream back under [`Command::ConfigWrite`], cut into
/// 14-byte packets like a [`crate::per_key`] message but with a zero
/// sub-mode nibble. The device echoes each packet back unchanged.
pub fn config_write(stream: &[u8]) -> Vec<Packet> {
    stream_packets(Command::ConfigWrite, stream)
}

fn stream_packets(command: Command, stream: &[u8]) -> Vec<Packet> {
    let chunks: Vec<&[u8]> = stream.chunks(PAYLOAD_LEN).collect();
    let total = chunks.len() as u8;
    chunks
        .iter()
        .enumerate()
        .map(|(i, p)| Packet::new(command, total, i as u8, p.len() as u8, p))
        .collect()
}

/// Joins the payloads of one multi-packet stream, as sent for the
/// configuration read reply and the configuration and key-matrix
/// writes. `None` unless the packets are one stream in order: same
/// command, `total` equal to the packet count, indexes `0..total`,
/// and full 14-byte payloads except possibly the last.
pub fn reassemble_stream(packets: &[Packet]) -> Option<Vec<u8>> {
    let first = packets.first()?;
    let mut stream = Vec::new();
    for (i, p) in packets.iter().enumerate() {
        let plen = usize::from(p.byte4() & 0x0F);
        if p.command() != first.command()
            || usize::from(p.total()) != packets.len()
            || usize::from(p.index()) != i
            || plen > PAYLOAD_LEN
            || (i + 1 < packets.len() && plen != PAYLOAD_LEN)
        {
            return None;
        }
        stream.extend_from_slice(&p.payload()[..plen]);
    }
    Some(stream)
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
