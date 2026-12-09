use crate::lighting::Rgb;
use crate::packet::Command;
use crate::packet::PAYLOAD_LEN;
use crate::packet::Packet;

/// Attempts for one multi-packet read before giving up.
pub const READ_ATTEMPTS: u8 = 3;
/// Tries per packet for one multi-packet write before giving up.
pub const WRITE_TRIES: u8 = 5;
/// Delay between realtime packets, in milliseconds. The sender waits
/// this long before each packet; there is no acknowledgement.
pub const PACKET_GAP_MS: u64 = 10;
/// Maximum encoded size of one realtime color-group frame, in bytes.
pub const RT_MAX: usize = 200;
/// Realtime sub-mode: per-LED color groups (`R G B count led*count`).
pub const REALTIME_PER_KEY: u8 = 1;
/// Realtime sub-mode: one color on every key (`R G B`).
pub const REALTIME_SOLID: u8 = 2;

/// Builds the single request packet that starts a read.
pub fn get_request(command: Command, sub: u8) -> Packet {
    Packet::new(command, 1, 0, sub << 4, &[])
}

/// Number of packets needed to carry `len` bytes.
pub fn packet_count(len: usize) -> usize {
    len.div_ceil(PAYLOAD_LEN)
}

/// Cuts `data` into write packets for `command` and `sub`.
/// An empty block needs no packets.
pub fn write_packets(command: Command, sub: u8, data: &[u8]) -> Vec<Packet> {
    let total = packet_count(data.len());
    (0..total)
        .map(|idx| {
            let chunk = &data[idx * PAYLOAD_LEN..((idx + 1) * PAYLOAD_LEN).min(data.len())];
            Packet::new(
                command,
                total as u8,
                idx as u8,
                (sub << 4) | chunk.len() as u8,
                chunk,
            )
        })
        .collect()
}

/// Cuts realtime data into `0x88` packets. No acknowledgement is
/// expected; the sender waits [`PACKET_GAP_MS`] before each packet.
pub fn realtime_packets(sub: u8, data: &[u8]) -> Vec<Packet> {
    write_packets(Command::Realtime, sub, data)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupsError {
    /// The encoded groups exceed [`RT_MAX`] bytes.
    TooLarge(usize),
}

/// Encodes realtime per-key color groups: `R G B count led*count` per group.
/// Keys are LED indices. Errs when the stream exceeds [`RT_MAX`] bytes;
/// the caller quantizes colors or drops black keys first, as the source does.
pub fn encode_realtime_groups<'a>(
    groups: impl IntoIterator<Item = (Rgb, &'a [u8])>,
) -> Result<Vec<u8>, GroupsError> {
    let mut stream = Vec::new();
    for (c, keys) in groups {
        for chunk in keys.chunks(u8::MAX as usize) {
            stream.extend_from_slice(&[c.r, c.g, c.b, chunk.len() as u8]);
            stream.extend_from_slice(chunk);
        }
    }
    if stream.len() > RT_MAX {
        return Err(GroupsError::TooLarge(stream.len()));
    }
    Ok(stream)
}

/// Why a transfer failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferError {
    /// A read exhausted its attempts.
    ReadFailed { command: u8, sub: u8 },
    /// A write packet exhausted its tries.
    WriteFailed { command: u8, index: u8 },
}

/// State of a multi-packet read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadState {
    Idle,
    Awaiting {
        command: Command,
        sub: u8,
        attempt: u8,
        total: Option<u8>,
        parts: Vec<Option<Vec<u8>>>,
    },
    Done(Vec<u8>),
    Failed(TransferError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadEvent {
    Start { command: Command, sub: u8 },
    Reply(Packet),
    Timeout,
}

/// Effects a read step asks the caller to perform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadEffect {
    Send(Packet),
}

fn read_retry(command: Command, sub: u8, attempt: u8) -> (ReadState, Vec<ReadEffect>) {
    if attempt >= READ_ATTEMPTS {
        (
            ReadState::Failed(TransferError::ReadFailed {
                command: command.byte(),
                sub,
            }),
            Vec::new(),
        )
    } else {
        (
            ReadState::Awaiting {
                command,
                sub,
                attempt: attempt + 1,
                total: None,
                parts: Vec::new(),
            },
            vec![ReadEffect::Send(get_request(command, sub))],
        )
    }
}

/// One step of a multi-packet read. Pure: performs no I/O.
///
/// Replies are matched on the low 7 bits of the command byte, as in the
/// source. A reply with bit 7 set in its command or total byte fails the
/// attempt. A packet whose total disagrees with the first packet's total,
/// or whose index is out of range, is ignored.
pub fn read_step(state: ReadState, event: ReadEvent) -> (ReadState, Vec<ReadEffect>) {
    match (state, event) {
        (_, ReadEvent::Start { command, sub }) => (
            ReadState::Awaiting {
                command,
                sub,
                attempt: 1,
                total: None,
                parts: Vec::new(),
            },
            vec![ReadEffect::Send(get_request(command, sub))],
        ),
        (
            ReadState::Awaiting {
                command,
                sub,
                attempt,
                total,
                mut parts,
            },
            ReadEvent::Reply(p),
        ) => {
            if (p.command().byte() & 0x7f) != command.byte() {
                return (
                    ReadState::Awaiting {
                        command,
                        sub,
                        attempt,
                        total,
                        parts,
                    },
                    Vec::new(),
                );
            }
            if p.command().byte() & 0x80 != 0 || p.total() & 0x80 != 0 {
                return read_retry(command, sub, attempt);
            }
            let pkt_total = p.total() & 0x7f;
            let known = match total {
                Some(t) => {
                    if t != pkt_total {
                        return (
                            ReadState::Awaiting {
                                command,
                                sub,
                                attempt,
                                total,
                                parts,
                            },
                            Vec::new(),
                        );
                    }
                    t
                }
                None => {
                    parts = vec![None; pkt_total as usize];
                    pkt_total
                }
            };
            let idx = p.index() as usize;
            if idx >= known as usize {
                return (
                    ReadState::Awaiting {
                        command,
                        sub,
                        attempt,
                        total: Some(known),
                        parts,
                    },
                    Vec::new(),
                );
            }
            let len = (p.byte4() & 0x0f).min(PAYLOAD_LEN as u8) as usize;
            parts[idx] = Some(p.payload()[..len].to_vec());
            if p.index() + 1 >= known && parts.iter().all(|x| x.is_some()) {
                let mut out = Vec::new();
                for bytes in parts.iter().flatten() {
                    out.extend_from_slice(bytes);
                }
                (ReadState::Done(out), Vec::new())
            } else if p.index() + 1 >= known {
                read_retry(command, sub, attempt)
            } else {
                (
                    ReadState::Awaiting {
                        command,
                        sub,
                        attempt,
                        total: Some(known),
                        parts,
                    },
                    Vec::new(),
                )
            }
        }
        (
            ReadState::Awaiting {
                command,
                sub,
                attempt,
                ..
            },
            ReadEvent::Timeout,
        ) => read_retry(command, sub, attempt),
        (other_state, _) => (other_state, Vec::new()),
    }
}

/// State of a multi-packet write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteState {
    Idle,
    AwaitingAck {
        command: Command,
        sub: u8,
        data: Vec<u8>,
        index: usize,
        attempt: u8,
    },
    Done,
    Failed(TransferError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteEvent {
    Start {
        command: Command,
        sub: u8,
        data: Vec<u8>,
    },
    Reply(Packet),
    Timeout,
}

/// Effects a write step asks the caller to perform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteEffect {
    Send(Packet),
}

fn write_packet(command: Command, sub: u8, data: &[u8], index: usize) -> Packet {
    let total = packet_count(data.len()) as u8;
    let start = index * PAYLOAD_LEN;
    let end = ((index + 1) * PAYLOAD_LEN).min(data.len());
    let chunk = &data[start..end];
    Packet::new(
        command,
        total,
        index as u8,
        (sub << 4) | chunk.len() as u8,
        chunk,
    )
}

/// One step of a multi-packet write. Pure: performs no I/O.
///
/// An acknowledgement counts when its command matches on the low 7 bits,
/// its total byte has bit 7 clear, and its index byte equals the packet
/// just sent. A mismatching packet (another worker's traffic) is ignored;
/// a matching but wrong acknowledgement retries the same packet, up to
/// [`WRITE_TRIES`] tries.
pub fn write_step(state: WriteState, event: WriteEvent) -> (WriteState, Vec<WriteEffect>) {
    match (state, event) {
        (_, WriteEvent::Start { command, sub, data }) => {
            if data.is_empty() {
                (WriteState::Done, Vec::new())
            } else {
                let p = write_packet(command, sub, &data, 0);
                (
                    WriteState::AwaitingAck {
                        command,
                        sub,
                        data,
                        index: 0,
                        attempt: 1,
                    },
                    vec![WriteEffect::Send(p)],
                )
            }
        }
        (
            WriteState::AwaitingAck {
                command,
                sub,
                data,
                index,
                attempt,
            },
            WriteEvent::Reply(p),
        ) => {
            if (p.command().byte() & 0x7f) != command.byte() {
                return (
                    WriteState::AwaitingAck {
                        command,
                        sub,
                        data,
                        index,
                        attempt,
                    },
                    Vec::new(),
                );
            }
            if p.total() & 0x80 == 0 && p.index() as usize == index {
                let next = index + 1;
                if next >= packet_count(data.len()) {
                    (WriteState::Done, Vec::new())
                } else {
                    let pkt = write_packet(command, sub, &data, next);
                    (
                        WriteState::AwaitingAck {
                            command,
                            sub,
                            data,
                            index: next,
                            attempt: 1,
                        },
                        vec![WriteEffect::Send(pkt)],
                    )
                }
            } else if attempt >= WRITE_TRIES {
                (
                    WriteState::Failed(TransferError::WriteFailed {
                        command: command.byte(),
                        index: index as u8,
                    }),
                    Vec::new(),
                )
            } else {
                let pkt = write_packet(command, sub, &data, index);
                (
                    WriteState::AwaitingAck {
                        command,
                        sub,
                        data,
                        index,
                        attempt: attempt + 1,
                    },
                    vec![WriteEffect::Send(pkt)],
                )
            }
        }
        (
            WriteState::AwaitingAck {
                command,
                sub,
                data,
                index,
                attempt,
            },
            WriteEvent::Timeout,
        ) => {
            if attempt >= WRITE_TRIES {
                (
                    WriteState::Failed(TransferError::WriteFailed {
                        command: command.byte(),
                        index: index as u8,
                    }),
                    Vec::new(),
                )
            } else {
                let pkt = write_packet(command, sub, &data, index);
                (
                    WriteState::AwaitingAck {
                        command,
                        sub,
                        data,
                        index,
                        attempt: attempt + 1,
                    },
                    vec![WriteEffect::Send(pkt)],
                )
            }
        }
        (other_state, _) => (other_state, Vec::new()),
    }
}

#[cfg(test)]
#[path = "transfer_tests.rs"]
mod tests;
