use crate::lighting::Rgb;
use crate::model::Model;

/// HID feature report ID on the wired interface. Byte 0 of every report.
pub const REPORT_ID: u8 = 0x06;
/// Full report length, report ID included.
pub const REPORT_LEN: usize = 520;
/// Bytes before the payload: report ID, command, sub, zero, total, index,
/// and the little-endian payload length.
pub const WIRED_HEADER_LEN: usize = 8;
/// Payload bytes one report can carry after the header.
pub const WIRED_PAGE_LEN: usize = 512;
/// Most LED triplets that fit after the 8-byte header.
pub const MAX_DIRECT_LEDS: usize = (REPORT_LEN - WIRED_HEADER_LEN) / 3;

const MODEL_BYTE: usize = 13;
const PAYLOAD_START: usize = WIRED_HEADER_LEN;

/// Command byte (report byte 1) for a wired transfer. `Other` carries any
/// byte without a named variant; some such bytes are documented commands
/// that must never be sent, so they deliberately have no named variant here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WiredCommand {
    /// Product signature read.
    GetPsd,
    /// Write the keymap matrix; sub selects the layer.
    SetMatrix,
    /// Read the keymap matrix; sub selects the layer.
    GetMatrix,
    /// Write the 128-byte LED settings block.
    SetLed,
    /// Read the 128-byte LED settings block.
    GetLed,
    /// Write macro data.
    SetMacro,
    /// Read macro data.
    GetMacro,
    /// Write per-key colors; sub is the caller argument.
    SetGame,
    /// Read per-key colors; sub is the caller argument.
    GetGame,
    /// Direct per-LED RGB stream (write).
    SetRealData,
    /// Read back the direct data (read).
    GetRealData,
    /// Write the RGB palette table.
    SetRgbTable,
    /// Read the RGB palette table.
    GetRgbTable,
    /// Write screen parameters.
    SetScreenParam,
    /// A command byte with no named variant here.
    Other(u8),
}

impl WiredCommand {
    pub const fn byte(self) -> u8 {
        match self {
            WiredCommand::GetPsd => 0x82,
            WiredCommand::SetMatrix => 0x03,
            WiredCommand::GetMatrix => 0x83,
            WiredCommand::SetLed => 0x04,
            WiredCommand::GetLed => 0x84,
            WiredCommand::SetMacro => 0x05,
            WiredCommand::GetMacro => 0x85,
            WiredCommand::SetGame => 0x06,
            WiredCommand::GetGame => 0x86,
            WiredCommand::SetRealData => 0x08,
            WiredCommand::GetRealData => 0x88,
            WiredCommand::SetRgbTable => 0x0A,
            WiredCommand::GetRgbTable => 0x8A,
            WiredCommand::SetScreenParam => 0x0B,
            WiredCommand::Other(b) => b,
        }
    }

    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0x82 => WiredCommand::GetPsd,
            0x03 => WiredCommand::SetMatrix,
            0x83 => WiredCommand::GetMatrix,
            0x04 => WiredCommand::SetLed,
            0x84 => WiredCommand::GetLed,
            0x05 => WiredCommand::SetMacro,
            0x85 => WiredCommand::GetMacro,
            0x06 => WiredCommand::SetGame,
            0x86 => WiredCommand::GetGame,
            0x08 => WiredCommand::SetRealData,
            0x88 => WiredCommand::GetRealData,
            0x0A => WiredCommand::SetRgbTable,
            0x8A => WiredCommand::GetRgbTable,
            0x0B => WiredCommand::SetScreenParam,
            b => WiredCommand::Other(b),
        }
    }
}

/// Why a wired report or page sequence could not be parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WiredParseError {
    /// Report length was not [`REPORT_LEN`] bytes.
    Length(usize),
    /// Byte 0 was not report ID [`REPORT_ID`].
    ReportId(u8),
    /// Header payload length exceeded [`WIRED_PAGE_LEN`].
    PayloadLength(usize),
    /// A page sequence had no pages.
    EmptyPages,
    /// Pages disagreed on the command byte.
    CommandMismatch {
        expected: WiredCommand,
        found: WiredCommand,
    },
    /// Pages disagreed on the total page count.
    TotalMismatch { expected: u8, found: u8 },
    /// More pages were supplied than the total page count.
    PageCountMismatch { expected: u8, found: usize },
    /// A page index appeared twice.
    DuplicatePage(u8),
    /// A page index was at or past the total page count.
    InvalidPageIndex { index: u8, total: u8 },
    /// A page index in `0..total` was absent (a short sequence).
    MissingPage(u8),
}

/// One 520-byte wired feature report.
///
/// | byte  | meaning                       |
/// |-------|-------------------------------|
/// | 0     | report ID `0x06`              |
/// | 1     | command                       |
/// | 2     | sub-command / param           |
/// | 3     | `0`                           |
/// | 4     | total pages                   |
/// | 5     | page index                    |
/// | 6..8  | payload length, little-endian |
/// | 8..   | payload, zero-padded          |
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct WiredReport([u8; REPORT_LEN]);

impl WiredReport {
    /// Parses one report read from the device. Validates the exact length,
    /// the report ID in byte 0, and that the payload length in bytes 6..8
    /// does not exceed [`WIRED_PAGE_LEN`].
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, WiredParseError> {
        let b: [u8; REPORT_LEN] = bytes
            .try_into()
            .map_err(|_| WiredParseError::Length(bytes.len()))?;
        if b[0] != REPORT_ID {
            return Err(WiredParseError::ReportId(b[0]));
        }
        let report = Self(b);
        let payload_len = report.payload_len();
        if payload_len > WIRED_PAGE_LEN {
            return Err(WiredParseError::PayloadLength(payload_len));
        }
        Ok(report)
    }

    pub fn bytes(&self) -> &[u8; REPORT_LEN] {
        &self.0
    }

    pub fn command(&self) -> WiredCommand {
        WiredCommand::from_byte(self.0[1])
    }

    pub fn sub(&self) -> u8 {
        self.0[2]
    }

    pub fn total(&self) -> u8 {
        self.0[4]
    }

    pub fn index(&self) -> u8 {
        self.0[5]
    }

    pub fn payload_len(&self) -> usize {
        usize::from(u16::from_le_bytes([self.0[6], self.0[7]]))
    }

    pub fn payload(&self) -> &[u8] {
        let end = PAYLOAD_START + self.payload_len().min(WIRED_PAGE_LEN);
        &self.0[PAYLOAD_START..end]
    }
}

impl std::fmt::Debug for WiredReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, b) in self.0.iter().take(PAYLOAD_START).enumerate() {
            if i > 0 {
                f.write_str(" ")?;
            }
            write!(f, "{b:02x}")?;
        }
        f.write_str(" ..")
    }
}

/// Frames a paged read request: header
/// `[0x06, cmd, sub, 0, total, index, len_lo, len_hi]` with a zero payload.
/// `chunk_len` is the reply chunk size written, little-endian, to bytes
/// 6..8.
pub fn read_page_request(
    cmd: WiredCommand,
    sub: u8,
    total: u8,
    index: u8,
    chunk_len: u16,
) -> WiredReport {
    let mut b = [0u8; REPORT_LEN];
    b[0] = REPORT_ID;
    b[1] = cmd.byte();
    b[2] = sub;
    b[4] = total;
    b[5] = index;
    b[6..8].copy_from_slice(&chunk_len.to_le_bytes());
    WiredReport(b)
}

/// Frames a read request: header
/// `[0x06, cmd, sub, 0, 1, 0, len_lo, len_hi]` with a zero payload.
/// `expected_len` is the reply size written, little-endian, to bytes 6..8.
pub fn read_request(cmd: WiredCommand, sub: u8, expected_len: u16) -> WiredReport {
    read_page_request(cmd, sub, 1, 0, expected_len)
}

/// The model ID request: send, then read the reply feature report.
/// The model ID is at reply byte 13 (`0xCD` F75, `0xA4` F99). See
/// `docs/protocol/wired.md`.
pub fn detect_request() -> WiredReport {
    read_request(WiredCommand::GetPsd, 1, 6)
}

/// Reads the model from a reply to [`detect_request`]. `None` if the reply
/// is too short or is not a report `0x06` reply.
pub fn parse_model(reply: &[u8]) -> Option<Model> {
    if reply.len() <= MODEL_BYTE || reply[0] != REPORT_ID {
        return None;
    }
    Some(Model::from_id(reply[MODEL_BYTE]))
}

/// A direct-mode frame (`0x08`): `colors[i]` is LED slot `i`, as an `R G B`
/// triplet from offset 8. Slots past `colors.len()` are zero.
///
/// Direct mode is not sticky: the frame must be resent at least once per
/// second or the board reverts to its onboard effect.
///
/// # Panics
/// If `colors` is longer than [`MAX_DIRECT_LEDS`].
pub fn direct_frame(colors: &[Rgb]) -> WiredReport {
    assert!(
        colors.len() <= MAX_DIRECT_LEDS,
        "direct frame holds at most {MAX_DIRECT_LEDS} LEDs"
    );
    let mut b = [0u8; REPORT_LEN];
    b[0] = REPORT_ID;
    b[1] = WiredCommand::SetRealData.byte();
    b[4] = 0x01;
    b[6..8].copy_from_slice(&378u16.to_le_bytes());
    for (i, c) in colors.iter().enumerate() {
        let at = PAYLOAD_START + i * 3;
        b[at] = c.r;
        b[at + 1] = c.g;
        b[at + 2] = c.b;
    }
    WiredReport(b)
}

fn encoded_page(cmd: WiredCommand, sub: u8, total: u8, index: u8, payload: &[u8]) -> WiredReport {
    let mut b = [0u8; REPORT_LEN];
    b[0] = REPORT_ID;
    b[1] = cmd.byte();
    b[2] = sub;
    b[4] = total;
    b[5] = index;
    b[6..8].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    b[PAYLOAD_START..PAYLOAD_START + payload.len()].copy_from_slice(payload);
    WiredReport(b)
}

/// Chunks `data` into [`WIRED_PAGE_LEN`]-byte pages, each framed with the
/// same command and sub, the page count in byte 4 and the page index in
/// byte 5. Empty `data` yields one page (`total` 1, `index` 0, length 0).
///
/// # Panics
/// If `data` needs more pages than the one-byte total can hold
/// ([`u8::MAX`]).
pub fn encode_pages(cmd: WiredCommand, sub: u8, data: &[u8]) -> Vec<WiredReport> {
    let total = if data.is_empty() {
        1
    } else {
        data.len().div_ceil(WIRED_PAGE_LEN)
    };
    assert!(
        total <= usize::from(u8::MAX),
        "wired transfer holds at most {} pages",
        u8::MAX
    );
    if data.is_empty() {
        return vec![encoded_page(cmd, sub, 1, 0, &[])];
    }
    data.chunks(WIRED_PAGE_LEN)
        .enumerate()
        .map(|(index, chunk)| encoded_page(cmd, sub, total as u8, index as u8, chunk))
        .collect()
}

/// Reassembles pages from [`encode_pages`] (or read from the device) into
/// one payload. Pages may arrive in any order; they are placed by index.
/// All pages must agree on command and total, and together they must cover
/// indexes `0..total` exactly once. An over-long slice reports
/// [`WiredParseError::PageCountMismatch`]; a short slice reports the first
/// [`WiredParseError::MissingPage`].
pub fn decode_pages(pages: &[WiredReport]) -> Result<Vec<u8>, WiredParseError> {
    let Some(first) = pages.first() else {
        return Err(WiredParseError::EmptyPages);
    };
    let command = first.command();
    let total = first.total();
    for page in pages {
        if page.command() != command {
            return Err(WiredParseError::CommandMismatch {
                expected: command,
                found: page.command(),
            });
        }
        if page.total() != total {
            return Err(WiredParseError::TotalMismatch {
                expected: total,
                found: page.total(),
            });
        }
    }
    if pages.len() > usize::from(total) {
        return Err(WiredParseError::PageCountMismatch {
            expected: total,
            found: pages.len(),
        });
    }
    let mut ordered: Vec<Option<&[u8]>> = vec![None; usize::from(total)];
    for page in pages {
        let index = usize::from(page.index());
        if index >= usize::from(total) {
            return Err(WiredParseError::InvalidPageIndex {
                index: page.index(),
                total,
            });
        }
        if ordered[index].is_some() {
            return Err(WiredParseError::DuplicatePage(page.index()));
        }
        ordered[index] = Some(page.payload());
    }
    for (index, slot) in ordered.iter().enumerate() {
        if slot.is_none() {
            return Err(WiredParseError::MissingPage(index as u8));
        }
    }
    let capacity = ordered.iter().flatten().map(|payload| payload.len()).sum();
    let mut data = Vec::with_capacity(capacity);
    for payload in ordered.into_iter().flatten() {
        data.extend_from_slice(payload);
    }
    Ok(data)
}

/// One key of the F75: its name, USB HID usage (page `0x07`), and LED slot
/// in the wired direct payload. The Fn key has usage `0`; it has no HID
/// usage and is reachable on the wired transport only by LED index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedIndex {
    pub key: &'static str,
    pub usage: u8,
    pub led: u8,
}

/// LED slot for a HID usage on a wired F75, so a per-key color request
/// keyed by usage can target either transport. `None` for usage `0` (no
/// key) and for usages the F75 has no LED for.
pub fn f75_led_for_usage(usage: u8) -> Option<u8> {
    if usage == 0 {
        return None;
    }
    F75_LED_INDEX
        .iter()
        .find(|entry| entry.usage == usage)
        .map(|entry| entry.led)
}

/// The F75 LED map: 80 LEDs in sparse slots 0..90. Right Alt and Menu have
/// no LED. Source: the OpenRGB `010c` device table, cross-checked against
/// SignalRGB's F75 layout. See `docs/protocol/wired.md`.
pub const F75_LED_INDEX: &[LedIndex] = &[
    LedIndex {
        key: "Esc",
        usage: 0x29,
        led: 0,
    },
    LedIndex {
        key: "F1",
        usage: 0x3A,
        led: 12,
    },
    LedIndex {
        key: "F2",
        usage: 0x3B,
        led: 18,
    },
    LedIndex {
        key: "F3",
        usage: 0x3C,
        led: 24,
    },
    LedIndex {
        key: "F4",
        usage: 0x3D,
        led: 30,
    },
    LedIndex {
        key: "F5",
        usage: 0x3E,
        led: 36,
    },
    LedIndex {
        key: "F6",
        usage: 0x3F,
        led: 42,
    },
    LedIndex {
        key: "F7",
        usage: 0x40,
        led: 48,
    },
    LedIndex {
        key: "F8",
        usage: 0x41,
        led: 54,
    },
    LedIndex {
        key: "F9",
        usage: 0x42,
        led: 60,
    },
    LedIndex {
        key: "F10",
        usage: 0x43,
        led: 66,
    },
    LedIndex {
        key: "F11",
        usage: 0x44,
        led: 72,
    },
    LedIndex {
        key: "F12",
        usage: 0x45,
        led: 78,
    },
    LedIndex {
        key: "Backtick",
        usage: 0x35,
        led: 1,
    },
    LedIndex {
        key: "1",
        usage: 0x1E,
        led: 7,
    },
    LedIndex {
        key: "2",
        usage: 0x1F,
        led: 13,
    },
    LedIndex {
        key: "3",
        usage: 0x20,
        led: 19,
    },
    LedIndex {
        key: "4",
        usage: 0x21,
        led: 25,
    },
    LedIndex {
        key: "5",
        usage: 0x22,
        led: 31,
    },
    LedIndex {
        key: "6",
        usage: 0x23,
        led: 37,
    },
    LedIndex {
        key: "7",
        usage: 0x24,
        led: 43,
    },
    LedIndex {
        key: "8",
        usage: 0x25,
        led: 49,
    },
    LedIndex {
        key: "9",
        usage: 0x26,
        led: 55,
    },
    LedIndex {
        key: "0",
        usage: 0x27,
        led: 61,
    },
    LedIndex {
        key: "Minus",
        usage: 0x2D,
        led: 67,
    },
    LedIndex {
        key: "Equals",
        usage: 0x2E,
        led: 73,
    },
    LedIndex {
        key: "Backspace",
        usage: 0x2A,
        led: 79,
    },
    LedIndex {
        key: "Delete",
        usage: 0x4C,
        led: 85,
    },
    LedIndex {
        key: "Tab",
        usage: 0x2B,
        led: 2,
    },
    LedIndex {
        key: "Q",
        usage: 0x14,
        led: 8,
    },
    LedIndex {
        key: "W",
        usage: 0x1A,
        led: 14,
    },
    LedIndex {
        key: "E",
        usage: 0x08,
        led: 20,
    },
    LedIndex {
        key: "R",
        usage: 0x15,
        led: 26,
    },
    LedIndex {
        key: "T",
        usage: 0x17,
        led: 32,
    },
    LedIndex {
        key: "Y",
        usage: 0x1C,
        led: 38,
    },
    LedIndex {
        key: "U",
        usage: 0x18,
        led: 44,
    },
    LedIndex {
        key: "I",
        usage: 0x0C,
        led: 50,
    },
    LedIndex {
        key: "O",
        usage: 0x12,
        led: 56,
    },
    LedIndex {
        key: "P",
        usage: 0x13,
        led: 62,
    },
    LedIndex {
        key: "Left Bracket",
        usage: 0x2F,
        led: 68,
    },
    LedIndex {
        key: "Right Bracket",
        usage: 0x30,
        led: 74,
    },
    LedIndex {
        key: "Backslash",
        usage: 0x31,
        led: 80,
    },
    LedIndex {
        key: "Page Up",
        usage: 0x4B,
        led: 86,
    },
    LedIndex {
        key: "Caps Lock",
        usage: 0x39,
        led: 3,
    },
    LedIndex {
        key: "A",
        usage: 0x04,
        led: 9,
    },
    LedIndex {
        key: "S",
        usage: 0x16,
        led: 15,
    },
    LedIndex {
        key: "D",
        usage: 0x07,
        led: 21,
    },
    LedIndex {
        key: "F",
        usage: 0x09,
        led: 27,
    },
    LedIndex {
        key: "G",
        usage: 0x0A,
        led: 33,
    },
    LedIndex {
        key: "H",
        usage: 0x0B,
        led: 39,
    },
    LedIndex {
        key: "J",
        usage: 0x0D,
        led: 45,
    },
    LedIndex {
        key: "K",
        usage: 0x0E,
        led: 51,
    },
    LedIndex {
        key: "L",
        usage: 0x0F,
        led: 57,
    },
    LedIndex {
        key: "Semicolon",
        usage: 0x33,
        led: 63,
    },
    LedIndex {
        key: "Quote",
        usage: 0x34,
        led: 69,
    },
    LedIndex {
        key: "Enter",
        usage: 0x28,
        led: 81,
    },
    LedIndex {
        key: "Page Down",
        usage: 0x4E,
        led: 87,
    },
    LedIndex {
        key: "Left Shift",
        usage: 0xE1,
        led: 4,
    },
    LedIndex {
        key: "Z",
        usage: 0x1D,
        led: 10,
    },
    LedIndex {
        key: "X",
        usage: 0x1B,
        led: 16,
    },
    LedIndex {
        key: "C",
        usage: 0x06,
        led: 22,
    },
    LedIndex {
        key: "V",
        usage: 0x19,
        led: 28,
    },
    LedIndex {
        key: "B",
        usage: 0x05,
        led: 34,
    },
    LedIndex {
        key: "N",
        usage: 0x11,
        led: 40,
    },
    LedIndex {
        key: "M",
        usage: 0x10,
        led: 46,
    },
    LedIndex {
        key: "Comma",
        usage: 0x36,
        led: 52,
    },
    LedIndex {
        key: "Period",
        usage: 0x37,
        led: 58,
    },
    LedIndex {
        key: "Slash",
        usage: 0x38,
        led: 64,
    },
    LedIndex {
        key: "Right Shift",
        usage: 0xE5,
        led: 70,
    },
    LedIndex {
        key: "Up Arrow",
        usage: 0x52,
        led: 82,
    },
    LedIndex {
        key: "End",
        usage: 0x4D,
        led: 88,
    },
    LedIndex {
        key: "Left Ctrl",
        usage: 0xE0,
        led: 5,
    },
    LedIndex {
        key: "Left Win",
        usage: 0xE3,
        led: 11,
    },
    LedIndex {
        key: "Left Alt",
        usage: 0xE2,
        led: 17,
    },
    LedIndex {
        key: "Space",
        usage: 0x2C,
        led: 35,
    },
    LedIndex {
        key: "Fn",
        usage: 0x00,
        led: 53,
    },
    LedIndex {
        key: "Right Ctrl",
        usage: 0xE4,
        led: 59,
    },
    LedIndex {
        key: "Left Arrow",
        usage: 0x50,
        led: 77,
    },
    LedIndex {
        key: "Down Arrow",
        usage: 0x51,
        led: 83,
    },
    LedIndex {
        key: "Right Arrow",
        usage: 0x4F,
        led: 89,
    },
];

#[cfg(test)]
#[path = "wired_tests.rs"]
mod tests;
