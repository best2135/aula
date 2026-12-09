/// HID report ID of the dongle's vendor channel. Byte 0 of every packet.
pub const REPORT_ID: u8 = 0x13;
/// Full packet length, report ID and checksum included.
pub const PACKET_LEN: usize = 20;
/// Payload bytes per packet (bytes 5..19).
pub const PAYLOAD_LEN: usize = 14;

const PAYLOAD_START: usize = 5;
const CHECKSUM: usize = PACKET_LEN - 1;

/// Command byte (packet byte 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Set the keymap matrix (sub-mode selects the layer).
    SetMatrix,
    /// Set the per-key color table.
    SetColors,
    /// Set the LED settings block.
    SetLed,
    /// Ask for the model ID. The reply carries it at byte 10.
    ModelId,
    /// Online (awake?) query.
    Hello,
    /// Set the RGB palette table.
    SetRgbTable,
    /// Unsolicited event from the keyboard.
    Event,
    /// Get the keymap matrix: `SetMatrix | 0x40`.
    GetMatrix,
    /// Get the per-key color table: `SetColors | 0x40`.
    GetColors,
    /// Get the LED settings block: `SetLed | 0x40`.
    GetLed,
    /// Get the RGB palette table: `SetRgbTable | 0x40`.
    GetRgbTable,
    /// Get status (battery).
    GetStatus,
    /// Realtime LED color data.
    Lighting,
    /// Write a configuration stream. The device echoes each packet back.
    ConfigWrite,
    /// Read a configuration stream. One empty query packet answers with
    /// a multi-packet stream under the same command byte.
    ConfigRead,
    /// Unsolicited device-to-host status packet.
    Notification,
    /// A command byte this crate does not name yet.
    Other(u8),
}

impl Command {
    pub fn byte(self) -> u8 {
        match self {
            Command::SetMatrix => 0x01,
            Command::SetColors => 0x02,
            Command::SetLed => 0x04,
            Command::ModelId => 0x05,
            Command::Hello => 0x07,
            Command::SetRgbTable => 0x09,
            Command::Event => 0x0a,
            Command::GetMatrix => 0x41,
            Command::GetColors => 0x42,
            Command::GetLed => 0x44,
            Command::GetRgbTable => 0x49,
            Command::GetStatus => 0x4a,
            Command::Lighting => 0x88,
            Command::ConfigWrite => 0x04,
            Command::ConfigRead => 0x44,
            Command::Notification => 0x0A,
            Command::Other(b) => b,
        }
    }

    pub fn from_byte(b: u8) -> Self {
        match b {
            0x01 => Command::SetMatrix,
            0x02 => Command::SetColors,
            0x04 => Command::SetLed,
            0x05 => Command::ModelId,
            0x07 => Command::Hello,
            0x09 => Command::SetRgbTable,
            0x0a => Command::Event,
            0x41 => Command::GetMatrix,
            0x42 => Command::GetColors,
            0x44 => Command::GetLed,
            0x49 => Command::GetRgbTable,
            0x4a => Command::GetStatus,
            0x88 => Command::Lighting,
            0x04 => Command::ConfigWrite,
            0x44 => Command::ConfigRead,
            0x0A => Command::Notification,
            b => Command::Other(b),
        }
    }

    /// The get partner of a set command: the set byte with bit 6 set.
    pub fn get_partner(self) -> Option<Self> {
        match self {
            Command::SetMatrix => Some(Command::GetMatrix),
            Command::SetColors => Some(Command::GetColors),
            Command::SetLed => Some(Command::GetLed),
            Command::SetRgbTable => Some(Command::GetRgbTable),
            _ => None,
        }
    }

    /// Whether this is a get command whose set partner exists.
    pub fn is_get(self) -> bool {
        matches!(
            self,
            Command::GetMatrix | Command::GetColors | Command::GetLed | Command::GetRgbTable
        )
    }
}

/// One checksummed 20-byte packet:
///
/// | byte  | meaning                                        |
/// |-------|------------------------------------------------|
/// | 0     | report ID `0x13`                               |
/// | 1     | command                                        |
/// | 2     | packets in this message                        |
/// | 3     | index of this packet                           |
/// | 4     | high nibble: sub-mode, low nibble: payload len |
/// | 5..19 | payload                                        |
/// | 19    | sum of bytes 0..19, mod 256                    |
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Packet([u8; PACKET_LEN]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    Length(usize),
    ReportId(u8),
    Checksum { expected: u8, found: u8 },
}

impl Packet {
    /// Builds a packet. `byte4` is sent as given; lighting packets put the
    /// sub-mode in its high nibble and the payload length in its low nibble.
    ///
    /// # Panics
    /// If `payload` is longer than [`PAYLOAD_LEN`].
    pub fn new(command: Command, total: u8, index: u8, byte4: u8, payload: &[u8]) -> Self {
        assert!(
            payload.len() <= PAYLOAD_LEN,
            "payload over {PAYLOAD_LEN} bytes"
        );
        let mut b = [0u8; PACKET_LEN];
        b[0] = REPORT_ID;
        b[1] = command.byte();
        b[2] = total;
        b[3] = index;
        b[4] = byte4;
        b[PAYLOAD_START..PAYLOAD_START + payload.len()].copy_from_slice(payload);
        b[CHECKSUM] = checksum(&b);
        Packet(b)
    }

    /// Parses a packet read from the device. Validates length, report ID and checksum.
    pub fn parse(bytes: &[u8]) -> Result<Self, ParseError> {
        let b: [u8; PACKET_LEN] = bytes
            .try_into()
            .map_err(|_| ParseError::Length(bytes.len()))?;
        if b[0] != REPORT_ID {
            return Err(ParseError::ReportId(b[0]));
        }
        let expected = checksum(&b);
        if b[CHECKSUM] != expected {
            return Err(ParseError::Checksum {
                expected,
                found: b[CHECKSUM],
            });
        }
        Ok(Packet(b))
    }

    pub fn bytes(&self) -> &[u8; PACKET_LEN] {
        &self.0
    }

    pub fn command(&self) -> Command {
        Command::from_byte(self.0[1])
    }

    pub fn total(&self) -> u8 {
        self.0[2]
    }

    pub fn index(&self) -> u8 {
        self.0[3]
    }

    pub fn byte4(&self) -> u8 {
        self.0[4]
    }

    pub fn payload(&self) -> &[u8; PAYLOAD_LEN] {
        self.0[PAYLOAD_START..CHECKSUM]
            .try_into()
            .unwrap_or(&[0; PAYLOAD_LEN])
    }
}

impl std::fmt::Debug for Packet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, b) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(" ")?;
            }
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

fn checksum(b: &[u8; PACKET_LEN]) -> u8 {
    b[..CHECKSUM].iter().fold(0u8, |s, &x| s.wrapping_add(x))
}

#[cfg(test)]
#[path = "packet_tests.rs"]
mod tests;
