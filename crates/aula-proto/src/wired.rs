use crate::lighting::Rgb;
use crate::model::Model;

/// HID feature report ID on the wired interface. Byte 0 of every report.
pub const REPORT_ID: u8 = 0x06;
/// Full report length, report ID included.
pub const REPORT_LEN: usize = 520;
/// Most LED triplets that fit after the 8-byte header.
pub const MAX_DIRECT_LEDS: usize = (REPORT_LEN - 8) / 3;

const MODEL_BYTE: usize = 13;
const PAYLOAD_START: usize = 8;

/// One 520-byte wired feature report.
///
/// | byte  | meaning                                  |
/// |-------|------------------------------------------|
/// | 0     | report ID `0x06`                         |
/// | 1     | command                                  |
/// | 2..6  | address                                  |
/// | 6..8  | payload length, little-endian            |
/// | 8..   | payload                                  |
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct WiredReport([u8; REPORT_LEN]);

impl WiredReport {
    pub fn bytes(&self) -> &[u8; REPORT_LEN] {
        &self.0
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

/// The model ID request: send, then read the reply feature report.
/// The model ID is at reply byte 13 (`0xCD` F75, `0xA4` F99). See
/// `docs/protocol/wired.md`.
pub fn detect_request() -> WiredReport {
    let mut b = [0u8; REPORT_LEN];
    b[0] = REPORT_ID;
    b[1] = 0x82;
    b[2] = 0x01;
    b[4] = 0x01;
    b[6] = 0x06;
    WiredReport(b)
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
    b[1] = 0x08;
    b[4] = 0x01;
    b[6] = 0x7A;
    b[7] = 0x01;
    for (i, c) in colors.iter().enumerate() {
        let at = PAYLOAD_START + i * 3;
        b[at] = c.r;
        b[at + 1] = c.g;
        b[at + 2] = c.b;
    }
    WiredReport(b)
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
