use aula_hid::Transport;
use aula_proto::{ColorTable, Frame, Keymap, Layer, RgbTable, key_for_led};
use aula_proto::{F75_ANSI, KeyId, PACKET_LEN, Packet, REPORT_ID, Rgb};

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

/// The canonical CLI name of a key (`space`, `esc`, `lshift`, `up`).
pub fn key_name(id: KeyId) -> &'static str {
    match id {
        KeyId::Esc => "esc",
        KeyId::F1 => "f1",
        KeyId::F2 => "f2",
        KeyId::F3 => "f3",
        KeyId::F4 => "f4",
        KeyId::F5 => "f5",
        KeyId::F6 => "f6",
        KeyId::F7 => "f7",
        KeyId::F8 => "f8",
        KeyId::F9 => "f9",
        KeyId::F10 => "f10",
        KeyId::F11 => "f11",
        KeyId::F12 => "f12",
        KeyId::Grave => "grave",
        KeyId::Num1 => "1",
        KeyId::Num2 => "2",
        KeyId::Num3 => "3",
        KeyId::Num4 => "4",
        KeyId::Num5 => "5",
        KeyId::Num6 => "6",
        KeyId::Num7 => "7",
        KeyId::Num8 => "8",
        KeyId::Num9 => "9",
        KeyId::Num0 => "0",
        KeyId::Minus => "minus",
        KeyId::Equal => "equal",
        KeyId::Backspace => "backspace",
        KeyId::Delete => "delete",
        KeyId::Tab => "tab",
        KeyId::Q => "q",
        KeyId::W => "w",
        KeyId::E => "e",
        KeyId::R => "r",
        KeyId::T => "t",
        KeyId::Y => "y",
        KeyId::U => "u",
        KeyId::I => "i",
        KeyId::O => "o",
        KeyId::P => "p",
        KeyId::LeftBracket => "leftbracket",
        KeyId::RightBracket => "rightbracket",
        KeyId::Backslash => "backslash",
        KeyId::PageUp => "pageup",
        KeyId::CapsLock => "capslock",
        KeyId::A => "a",
        KeyId::S => "s",
        KeyId::D => "d",
        KeyId::F => "f",
        KeyId::G => "g",
        KeyId::H => "h",
        KeyId::J => "j",
        KeyId::K => "k",
        KeyId::L => "l",
        KeyId::Semicolon => "semicolon",
        KeyId::Apostrophe => "apostrophe",
        KeyId::Enter => "enter",
        KeyId::PageDown => "pagedown",
        KeyId::LeftShift => "lshift",
        KeyId::Z => "z",
        KeyId::X => "x",
        KeyId::C => "c",
        KeyId::V => "v",
        KeyId::B => "b",
        KeyId::N => "n",
        KeyId::M => "m",
        KeyId::Comma => "comma",
        KeyId::Period => "period",
        KeyId::Slash => "slash",
        KeyId::RightShift => "rshift",
        KeyId::UpArrow => "up",
        KeyId::End => "end",
        KeyId::LeftControl => "lctrl",
        KeyId::LeftGui => "lgui",
        KeyId::LeftAlt => "lalt",
        KeyId::Space => "space",
        KeyId::Fn => "fn",
        KeyId::RightControl => "rctrl",
        KeyId::LeftArrow => "left",
        KeyId::DownArrow => "down",
        KeyId::RightArrow => "right",
    }
}

/// Every valid key name, in layout order.
pub fn valid_key_names() -> String {
    F75_ANSI
        .keys
        .iter()
        .map(|k| key_name(k.id))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Parses a key name case-insensitively (`Space`, `SPACE` and `space`
/// are the same key). The error lists every valid name.
pub fn parse_key_name(s: &str) -> Result<KeyId, String> {
    let lowered = s.to_ascii_lowercase();
    F75_ANSI
        .keys
        .iter()
        .find(|k| key_name(k.id) == lowered)
        .map(|k| k.id)
        .ok_or_else(|| format!("unknown key name {s:?}; valid names: {}", valid_key_names()))
}

/// Parses hex bytes given as one string (`1305..19`) or several
/// whitespace-separated tokens joined together.
/// Parses a transport name case-insensitively: `auto` means no
/// preference (`None`), `wired` and `dongle` select that transport.
pub fn parse_transport(s: &str) -> Result<Option<Transport>, String> {
    match s.to_ascii_lowercase().as_str() {
        "auto" => Ok(None),
        "wired" => Ok(Some(Transport::Wired)),
        "dongle" => Ok(Some(Transport::Dongle)),
        _ => Err(format!(
            "unknown transport {s:?}; valid transports: auto, wired, dongle"
        )),
    }
}

/// Builds a wired direct frame with every F75 key LED set to `color`.
pub fn solid_frame(color: Rgb) -> Frame {
    let mut frame = Frame::new();
    for key in F75_ANSI.keys {
        frame.set(key.led, color);
    }
    frame
}

/// Builds a wired direct frame setting only the listed `leds` to
/// `color`; every other LED is left unset (black in a direct frame).
pub fn keys_frame(color: Rgb, leds: &[u8]) -> Frame {
    let mut frame = Frame::new();
    for &led in leds {
        frame.set(led, color);
    }
    frame
}

/// Builds a wired direct frame for `aula identify`: `active_led` is
/// `active` and every other F75 key LED is `rest`.
pub fn identify_frame(active_led: u8, active: Rgb, rest: Rgb) -> Frame {
    let mut frame = Frame::new();
    for key in F75_ANSI.keys {
        frame.set(key.led, rest);
    }
    frame.set(active_led, active);
    frame
}

/// Parses a keymap layer name (`normal` or `fn`, case-insensitive).
pub fn parse_layer(s: &str) -> Result<Layer, String> {
    match s.to_ascii_lowercase().as_str() {
        "normal" => Ok(Layer::Normal),
        "fn" => Ok(Layer::Fn),
        _ => Err(format!("unknown layer {s:?}; valid layers: normal, fn")),
    }
}

/// The CLI name for the key at a matrix (LED) index. Index 84 is the
/// knob; other indices with no physical key on the ANSI board (the
/// ISO-only 75 and 76 included) keep a positional `index-N` name.
pub fn key_name_for_led(idx: usize) -> String {
    match key_for_led(idx) {
        Some(id) => key_name(id).to_string(),
        None if idx == 84 => "knob".to_string(),
        None => format!("index-{idx}"),
    }
}

/// Formats one keymap layer as `<led index> <key name> <action>` lines,
/// in matrix order, for `aula keymap`.
pub fn format_keymap(keymap: &Keymap) -> Vec<String> {
    keymap
        .entries
        .iter()
        .enumerate()
        .map(|(idx, action)| {
            format!(
                "{idx:>3} {:<12} {}",
                key_name_for_led(idx),
                action.display_name()
            )
        })
        .collect()
}

/// Formats one color as `#rrggbb` (lowercase).
pub fn hex_color(color: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

/// Validates a per-key color table group: `0..=15` only.
pub fn validate_color_group(group: u8) -> Result<u8, String> {
    if group <= 15 {
        Ok(group)
    } else {
        Err(format!("color group {group} out of range 0..=15"))
    }
}

/// Formats a per-key color table as `<index> <key name> #<rrggbb>`
/// lines, in LED order. Black entries are skipped unless `all`.
pub fn format_colors(table: &ColorTable, all: bool) -> Vec<String> {
    table
        .colors
        .iter()
        .enumerate()
        .filter(|(_, color)| all || color.r != 0 || color.g != 0 || color.b != 0)
        .map(|(idx, color)| format!("{idx} {} {}", key_name_for_led(idx), hex_color(*color)))
        .collect()
}

/// Formats the RGB palette table as one `<palette>: #rrggbb ...`
/// line per palette, in palette order.
pub fn format_palette(table: &RgbTable) -> Vec<String> {
    table
        .palettes
        .iter()
        .enumerate()
        .map(|(idx, palette)| {
            let colors: Vec<String> = palette.iter().map(|color| hex_color(*color)).collect();
            format!("{idx}: {}", colors.join(" "))
        })
        .collect()
}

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
