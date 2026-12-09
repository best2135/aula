use aula_proto::{PACKET_LEN, Packet, REPORT_ID, Rgb};

/// Command bytes documented in `docs/protocol/wireless.md`. `aula raw`
/// refuses anything else.
pub const DOCUMENTED_COMMANDS: [u8; 3] = [
    // Command::ModelId, Command::Online, Command::Realtime.
    0x05, 0x07, 0x88,
];

/// Parses `RRGGBB` (an optional leading `#` is allowed).
pub fn parse_rgb(s: &str) -> Result<Rgb, String> {
    let hex = s.strip_prefix('#').unwrap_or(s);
    if hex.len() != 6 {
        return Err(format!("color {s:?} is not RRGGBB"));
    }
    let pair = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| format!("color {s:?} is not hex RRGGBB"))
    };
    Ok(Rgb::new(pair(0)?, pair(2)?, pair(4)?))
}

/// Parses one HID usage ID in hex, with an optional `0x` prefix (`2c`, `0x2C`).
pub fn parse_usage(s: &str) -> Result<u8, String> {
    let hex = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    if hex.is_empty() || hex.len() > 2 {
        return Err(format!("usage {s:?} is not a 1-2 digit hex HID usage"));
    }
    u8::from_str_radix(hex, 16).map_err(|_| format!("usage {s:?} is not a hex HID usage"))
}

/// Parses hex bytes given as one string (`1305..19`) or several
/// whitespace-separated tokens joined together.
pub fn parse_hex_bytes(parts: &[String]) -> Result<Vec<u8>, String> {
    let joined: String = parts.concat();
    let hex = joined
        .strip_prefix("0x")
        .or_else(|| joined.strip_prefix("0X"))
        .unwrap_or(&joined);
    if hex.is_empty() {
        return Err("no hex bytes given".to_string());
    }
    if !hex.len().is_multiple_of(2) {
        return Err(format!("hex {hex:?} has an odd number of digits"));
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| format!("{hex:?} is not hex")))
        .collect()
}

/// Validates a raw packet: exactly [`PACKET_LEN`] bytes, report ID
/// `0x13`, a documented command byte, and a valid checksum.
pub fn validate_raw(bytes: &[u8]) -> Result<Packet, String> {
    if bytes.len() != PACKET_LEN {
        return Err(format!(
            "raw packet must be {PACKET_LEN} bytes, got {}",
            bytes.len()
        ));
    }
    if bytes[0] != REPORT_ID {
        return Err(format!(
            "raw packet must start with report ID {REPORT_ID:02x}, got {:02x}",
            bytes[0]
        ));
    }
    let command = bytes[1];
    if !DOCUMENTED_COMMANDS.contains(&command) {
        return Err(format!(
            "refusing to send undocumented command byte {command:02x}; \
             docs/protocol/wireless.md documents only 05, 07 and 88"
        ));
    }
    Packet::parse(bytes).map_err(|err| format!("invalid packet: {err:?}"))
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
