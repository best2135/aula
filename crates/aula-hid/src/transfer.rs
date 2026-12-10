use std::time::{Duration, Instant};

use aula_proto::{
    ColorTable, Command, Frame, Keymap, Layer, LedBlock, MACRO_BLOCK_SIZE, MACRO_BUFFER_SIZE,
    MACRO_READ_CMD, MACRO_WRITE_CMD, Model, Online, Packet, ReadEffect, ReadEvent, ReadState,
    RgbTable, Status, WriteEffect, WriteEvent, WriteState, model_query, read_step, write_step,
};

use crate::connection::Connection;
use crate::device::Transport;
use crate::error::Error;

/// Default wait for one packet reply before the transfer step retries.
pub const DEFAULT_PACKET_TIMEOUT: Duration = Duration::from_secs(1);
/// Default bound on a whole multi-packet transfer.
pub const DEFAULT_OVERALL_TIMEOUT: Duration = Duration::from_secs(15);

/// Packet-level I/O the transfer runners drive.
///
/// [`Connection`] implements it over the hidraw node; tests implement
/// it with an in-memory mock so no device is touched.
pub(crate) trait PacketIo {
    fn send_packet(&self, packet: &Packet) -> Result<(), Error>;
    fn recv_packet(&self, timeout: Duration) -> Result<Packet, Error>;
}

impl PacketIo for Connection {
    fn send_packet(&self, packet: &Packet) -> Result<(), Error> {
        self.send(packet)
    }

    fn recv_packet(&self, timeout: Duration) -> Result<Packet, Error> {
        self.recv(timeout)
    }
}

fn deadline_from(timeout: Duration) -> Result<Instant, Error> {
    Instant::now().checked_add(timeout).ok_or(Error::Timeout)
}

fn wait_until(deadline: Instant, packet_timeout: Duration) -> Result<Duration, Error> {
    let remaining = deadline
        .checked_duration_since(Instant::now())
        .ok_or(Error::Timeout)?;
    Ok(remaining.min(packet_timeout))
}

/// Reads one multi-packet block by driving `aula_proto::read_step`.
///
/// Sends the request packet the step asks for, feeds each reply (or a
/// per-packet timeout) back in, and returns the reassembled payload.
/// Stray packets are ignored by the step machine. Gives up with
/// [`Error::Timeout`] when `overall_timeout` elapses, which also caps
/// how long stray traffic can keep the read alive.
pub(crate) fn read_block_with<T: PacketIo>(
    io: &T,
    command: Command,
    sub: u8,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<Vec<u8>, Error> {
    let deadline = deadline_from(overall_timeout)?;
    let (mut state, mut effects) = read_step(ReadState::Idle, ReadEvent::Start { command, sub });
    loop {
        for effect in effects.drain(..) {
            let ReadEffect::Send(packet) = effect;
            io.send_packet(&packet)?;
        }
        match &state {
            ReadState::Done(bytes) => return Ok(bytes.clone()),
            ReadState::Failed(err) => return Err(Error::Transfer(*err)),
            ReadState::Idle => {
                return Err(Error::Protocol("read did not start".to_string()));
            }
            ReadState::Awaiting { .. } => {}
        }
        let wait = wait_until(deadline, packet_timeout)?;
        let event = match io.recv_packet(wait) {
            Ok(packet) => ReadEvent::Reply(packet),
            Err(Error::Timeout) => ReadEvent::Timeout,
            Err(err) => return Err(err),
        };
        let (next, next_effects) = read_step(state, event);
        state = next;
        effects = next_effects;
    }
}

/// Writes one multi-packet block by driving `aula_proto::write_step`.
///
/// Sends each packet the step asks for and waits for its
/// acknowledgement, retrying the packet the step machine resends on a
/// wrong acknowledgement or a per-packet timeout. Gives up with
/// [`Error::Timeout`] when `overall_timeout` elapses.
pub(crate) fn write_block_with<T: PacketIo>(
    io: &T,
    command: Command,
    sub: u8,
    data: &[u8],
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<(), Error> {
    let deadline = deadline_from(overall_timeout)?;
    let (mut state, mut effects) = write_step(
        WriteState::Idle,
        WriteEvent::Start {
            command,
            sub,
            data: data.to_vec(),
        },
    );
    loop {
        for effect in effects.drain(..) {
            let WriteEffect::Send(packet) = effect;
            io.send_packet(&packet)?;
        }
        match &state {
            WriteState::Done => return Ok(()),
            WriteState::Failed(err) => return Err(Error::Transfer(*err)),
            WriteState::Idle => {
                return Err(Error::Protocol("write did not start".to_string()));
            }
            WriteState::AwaitingAck { .. } => {}
        }
        let wait = wait_until(deadline, packet_timeout)?;
        let event = match io.recv_packet(wait) {
            Ok(packet) => WriteEvent::Reply(packet),
            Err(Error::Timeout) => WriteEvent::Timeout,
            Err(err) => return Err(err),
        };
        let (next, next_effects) = write_step(state, event);
        state = next;
        effects = next_effects;
    }
}

/// Reads the keyboard model over `io`: sends the model ID query and
/// returns the model carried at byte 10 of the matching reply,
/// discarding any other packets until the timeouts elapse.
pub(crate) fn read_model_with<T: PacketIo>(
    io: &T,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<Model, Error> {
    let start = Instant::now();
    let overall_deadline = start.checked_add(overall_timeout).ok_or(Error::Timeout)?;
    let packet_deadline = start.checked_add(packet_timeout).ok_or(Error::Timeout)?;
    io.send_packet(&model_query())?;
    loop {
        let deadline = packet_deadline.min(overall_deadline);
        let wait = deadline
            .checked_duration_since(Instant::now())
            .ok_or(Error::Timeout)?;
        match io.recv_packet(wait) {
            Ok(packet) => {
                if let Some(model) = Model::from_reply(&packet) {
                    return Ok(model);
                }
            }
            Err(Error::Timeout) => return Err(Error::Timeout),
            Err(err) => return Err(err),
        }
    }
}

/// Reads the online (awake?) reply over `io`.
pub(crate) fn read_online_with<T: PacketIo>(
    io: &T,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<Online, Error> {
    let bytes = read_block_with(io, Command::Online, 0, packet_timeout, overall_timeout)?;
    Ok(Online::from_payload(&bytes))
}

/// Reads the status (battery) reply over `io`.
pub(crate) fn read_status_with<T: PacketIo>(
    io: &T,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<Status, Error> {
    let bytes = read_block_with(io, Command::GetStatus, 0, packet_timeout, overall_timeout)?;
    Status::from_payload(&bytes)
        .ok_or_else(|| Error::Protocol(format!("invalid status payload: {bytes:02x?}")))
}

/// Reads and parses the LED settings block over `io`.
pub(crate) fn read_led_block_with<T: PacketIo>(
    io: &T,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<LedBlock, Error> {
    let bytes = read_block_with(io, Command::GetLed, 0, packet_timeout, overall_timeout)?;
    LedBlock::parse(&bytes)
        .map_err(|err| Error::Protocol(format!("invalid LED settings block: {err:?}")))
}

/// Reads and parses one keymap layer over `io`.
pub(crate) fn read_keymap_with<T: PacketIo>(
    io: &T,
    layer: Layer,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<Keymap, Error> {
    let bytes = read_block_with(
        io,
        Command::GetMatrix,
        layer.sub(),
        packet_timeout,
        overall_timeout,
    )?;
    Keymap::parse(&bytes)
        .map_err(|err| Error::Protocol(format!("invalid keymap layer bytes: {err:?}")))
}

/// Reads and parses one per-key color table group over `io`.
pub(crate) fn read_color_table_with<T: PacketIo>(
    io: &T,
    group: u8,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<ColorTable, Error> {
    let bytes = read_block_with(
        io,
        Command::GetColors,
        group,
        packet_timeout,
        overall_timeout,
    )?;
    ColorTable::parse(&bytes)
        .map_err(|err| Error::Protocol(format!("invalid color table bytes: {err:?}")))
}

/// Reads and parses the RGB palette table over `io`.
pub(crate) fn read_rgb_table_with<T: PacketIo>(
    io: &T,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<RgbTable, Error> {
    let bytes = read_block_with(io, Command::GetRgbTable, 0, packet_timeout, overall_timeout)?;
    RgbTable::parse(&bytes)
        .map_err(|err| Error::Protocol(format!("invalid RGB table bytes: {err:?}")))
}

/// Reads one raw macro buffer block over `io`.
pub(crate) fn read_macro_block_with<T: PacketIo>(
    io: &T,
    block_index: u8,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<Vec<u8>, Error> {
    read_block_with(
        io,
        Command::from_byte(MACRO_READ_CMD),
        block_index,
        packet_timeout,
        overall_timeout,
    )
}

/// Writes the LED settings block over `io`.
pub(crate) fn write_led_block_with<T: PacketIo>(
    io: &T,
    block: &LedBlock,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<(), Error> {
    write_block_with(
        io,
        Command::SetLed,
        0,
        &block.encode(),
        packet_timeout,
        overall_timeout,
    )
}

/// Writes one keymap layer over `io`.
pub(crate) fn write_keymap_with<T: PacketIo>(
    io: &T,
    layer: Layer,
    keymap: &Keymap,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<(), Error> {
    write_block_with(
        io,
        Command::SetMatrix,
        layer.sub(),
        &keymap.encode(),
        packet_timeout,
        overall_timeout,
    )
}

/// Writes one per-key color table group over `io`.
pub(crate) fn write_color_table_with<T: PacketIo>(
    io: &T,
    group: u8,
    colors: &ColorTable,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<(), Error> {
    write_block_with(
        io,
        Command::SetColors,
        group,
        &colors.encode(),
        packet_timeout,
        overall_timeout,
    )
}

/// Writes the RGB palette table over `io`.
pub(crate) fn write_rgb_table_with<T: PacketIo>(
    io: &T,
    table: &RgbTable,
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<(), Error> {
    write_block_with(
        io,
        Command::SetRgbTable,
        0,
        &table.encode(),
        packet_timeout,
        overall_timeout,
    )
}

/// Writes the whole macro buffer over `io` as 512-byte blocks:
/// block `n` goes out under sub-mode `n` with the macro write
/// command, each block cut into packets and acknowledged by the
/// write runner. Rejects buffers over [`MACRO_BUFFER_SIZE`] before
/// anything is sent.
pub(crate) fn write_macro_buffer_with<T: PacketIo>(
    io: &T,
    buffer: &[u8],
    packet_timeout: Duration,
    overall_timeout: Duration,
) -> Result<(), Error> {
    if buffer.len() > MACRO_BUFFER_SIZE {
        return Err(Error::Protocol(format!(
            "macro buffer too large: {} bytes (max {MACRO_BUFFER_SIZE})",
            buffer.len()
        )));
    }
    for (block_idx, block) in buffer.chunks(MACRO_BLOCK_SIZE).enumerate() {
        let sub = u8::try_from(block_idx)
            .map_err(|_| Error::Protocol(format!("macro block index too large: {block_idx}")))?;
        write_block_with(
            io,
            Command::from_byte(MACRO_WRITE_CMD),
            sub,
            block,
            packet_timeout,
            overall_timeout,
        )?;
    }
    Ok(())
}

impl Connection {
    /// Reads one multi-packet block, reassembling the reply packets
    /// for `command` and `sub`: per-packet waits of `packet_timeout`,
    /// bounded overall by `overall_timeout`.
    pub fn read_block(
        &self,
        command: Command,
        sub: u8,
        packet_timeout: Duration,
        overall_timeout: Duration,
    ) -> Result<Vec<u8>, Error> {
        read_block_with(self, command, sub, packet_timeout, overall_timeout)
    }

    /// Writes one multi-packet block under `command` and `sub`,
    /// waiting up to `packet_timeout` for each acknowledgement,
    /// bounded overall by `overall_timeout`.
    pub fn write_block(
        &self,
        command: Command,
        sub: u8,
        data: &[u8],
        packet_timeout: Duration,
        overall_timeout: Duration,
    ) -> Result<(), Error> {
        write_block_with(self, command, sub, data, packet_timeout, overall_timeout)
    }

    /// Reads the keyboard model (F75, F99 or unknown ID).
    pub fn read_model(&self) -> Result<Model, Error> {
        match self.info().transport {
            Transport::Dongle => {
                read_model_with(self, DEFAULT_PACKET_TIMEOUT, DEFAULT_OVERALL_TIMEOUT)
            }
            Transport::Wired => crate::wired::read_model_with(self),
        }
    }

    /// Reads whether the keyboard reports itself awake. A wired
    /// keyboard has no online reply; a successful read over the
    /// feature report path means it is awake.
    pub fn read_online(&self) -> Result<Online, Error> {
        match self.info().transport {
            Transport::Dongle => {
                read_online_with(self, DEFAULT_PACKET_TIMEOUT, DEFAULT_OVERALL_TIMEOUT)
            }
            Transport::Wired => Ok(Online::Awake),
        }
    }

    /// Reads the status reply (battery percent and second byte).
    /// Unsupported over the wired transport.
    pub fn read_status(&self) -> Result<Status, Error> {
        match self.info().transport {
            Transport::Dongle => {
                read_status_with(self, DEFAULT_PACKET_TIMEOUT, DEFAULT_OVERALL_TIMEOUT)
            }
            Transport::Wired => Err(Error::UnsupportedTransport(Transport::Wired)),
        }
    }

    /// Reads the 128-byte LED settings block.
    pub fn read_led_block(&self) -> Result<LedBlock, Error> {
        match self.info().transport {
            Transport::Dongle => {
                read_led_block_with(self, DEFAULT_PACKET_TIMEOUT, DEFAULT_OVERALL_TIMEOUT)
            }
            Transport::Wired => crate::wired::read_led_block_with(self),
        }
    }

    /// Reads one keymap layer (normal or Fn).
    pub fn read_keymap(&self, layer: Layer) -> Result<Keymap, Error> {
        match self.info().transport {
            Transport::Dongle => {
                read_keymap_with(self, layer, DEFAULT_PACKET_TIMEOUT, DEFAULT_OVERALL_TIMEOUT)
            }
            Transport::Wired => crate::wired::read_keymap_with(self, layer),
        }
    }

    /// Reads one per-key color table group (`group` is the sub-mode).
    pub fn read_color_table(&self, group: u8) -> Result<ColorTable, Error> {
        match self.info().transport {
            Transport::Dongle => {
                read_color_table_with(self, group, DEFAULT_PACKET_TIMEOUT, DEFAULT_OVERALL_TIMEOUT)
            }
            Transport::Wired => crate::wired::read_color_table_with(self, group),
        }
    }

    /// Reads the RGB palette table.
    pub fn read_rgb_table(&self) -> Result<RgbTable, Error> {
        match self.info().transport {
            Transport::Dongle => {
                read_rgb_table_with(self, DEFAULT_PACKET_TIMEOUT, DEFAULT_OVERALL_TIMEOUT)
            }
            Transport::Wired => crate::wired::read_rgb_table_with(self),
        }
    }

    /// Reads one raw 512-byte macro buffer block by index.
    pub fn read_macro_block(&self, block_index: u8) -> Result<Vec<u8>, Error> {
        match self.info().transport {
            Transport::Dongle => read_macro_block_with(
                self,
                block_index,
                DEFAULT_PACKET_TIMEOUT,
                DEFAULT_OVERALL_TIMEOUT,
            ),
            Transport::Wired => crate::wired::read_macro_block_with(self, block_index),
        }
    }

    /// Reads the whole 4096-byte macro buffer: all 8 pages over the
    /// wired transport, or the 8 blocks in order over the dongle.
    pub fn read_macro_buffer(&self) -> Result<Vec<u8>, Error> {
        match self.info().transport {
            Transport::Dongle => {
                let mut buffer = Vec::with_capacity(MACRO_BUFFER_SIZE);
                for index in 0..(MACRO_BUFFER_SIZE / MACRO_BLOCK_SIZE) {
                    let block = u8::try_from(index).map_err(|_| {
                        Error::Protocol(format!("macro block index too large: {index}"))
                    })?;
                    buffer.extend(self.read_macro_block(block)?);
                }
                Ok(buffer)
            }
            Transport::Wired => crate::wired::read_macro_buffer_with(self),
        }
    }

    /// Writes the 128-byte LED settings block.
    pub fn write_led_block(&self, block: &LedBlock) -> Result<(), Error> {
        match self.info().transport {
            Transport::Dongle => {
                write_led_block_with(self, block, DEFAULT_PACKET_TIMEOUT, DEFAULT_OVERALL_TIMEOUT)
            }
            Transport::Wired => crate::wired::write_led_block_with(self, block),
        }
    }

    /// Writes one keymap layer (normal or Fn).
    pub fn write_keymap(&self, layer: Layer, keymap: &Keymap) -> Result<(), Error> {
        match self.info().transport {
            Transport::Dongle => write_keymap_with(
                self,
                layer,
                keymap,
                DEFAULT_PACKET_TIMEOUT,
                DEFAULT_OVERALL_TIMEOUT,
            ),
            Transport::Wired => crate::wired::write_keymap_with(self, layer, keymap),
        }
    }

    /// Writes one per-key color table group (`group` is the sub-mode).
    pub fn write_color_table(&self, group: u8, colors: &ColorTable) -> Result<(), Error> {
        match self.info().transport {
            Transport::Dongle => write_color_table_with(
                self,
                group,
                colors,
                DEFAULT_PACKET_TIMEOUT,
                DEFAULT_OVERALL_TIMEOUT,
            ),
            Transport::Wired => crate::wired::write_color_table_with(self, group, colors),
        }
    }

    /// Writes the RGB palette table.
    pub fn write_rgb_table(&self, table: &RgbTable) -> Result<(), Error> {
        match self.info().transport {
            Transport::Dongle => {
                write_rgb_table_with(self, table, DEFAULT_PACKET_TIMEOUT, DEFAULT_OVERALL_TIMEOUT)
            }
            Transport::Wired => crate::wired::write_rgb_table_with(self, table),
        }
    }

    /// Writes the whole macro buffer as 512-byte blocks, sub-mode =
    /// block index. Rejects buffers over [`MACRO_BUFFER_SIZE`].
    pub fn write_macro_buffer(&self, buffer: &[u8]) -> Result<(), Error> {
        match self.info().transport {
            Transport::Dongle => write_macro_buffer_with(
                self,
                buffer,
                DEFAULT_PACKET_TIMEOUT,
                DEFAULT_OVERALL_TIMEOUT,
            ),
            Transport::Wired => crate::wired::write_macro_buffer_with(self, buffer),
        }
    }

    /// Sends one direct-mode lighting frame. Wired transport only:
    /// the frame's first [`MATRIX_ENTRIES`] slots go out as one
    /// `0x08` feature report. The dongle has no direct frame.
    ///
    /// [`MATRIX_ENTRIES`]: aula_proto::MATRIX_ENTRIES
    pub fn send_direct_frame(&self, frame: &Frame) -> Result<(), Error> {
        match self.info().transport {
            Transport::Dongle => Err(Error::UnsupportedTransport(Transport::Dongle)),
            Transport::Wired => crate::wired::send_direct_frame_with(self, frame),
        }
    }
}

#[cfg(test)]
#[path = "transfer_tests.rs"]
mod tests;
