//! Keycode value tables for keymap entries. Facts from a third-party
//! WebHID configurator; see `docs/protocol/keycodes.md`.

/// Entry type byte for the Fn key itself.
pub const FN_TYPE: u8 = 0x0d;

/// A named 4-byte keymap entry preset (mouse, command or special).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedBytes {
    pub bytes: [u8; 4],
    pub name: &'static str,
}

/// Modifier bits for type-`0x00` entries: `(bit, name)`.
pub const MODIFIERS: [(u8, &str); 8] = [
    (0x01, "Ctrl"),
    (0x02, "Shift"),
    (0x04, "Alt"),
    (0x08, "Win"),
    (0x10, "Right Ctrl"),
    (0x20, "Right Shift"),
    (0x40, "Right Alt"),
    (0x80, "Right Win"),
];

/// HID keyboard usages (page `0x07`): `(usage, short name)`.
pub const HID_USAGES: &[(u8, &str)] = &[
    (0x04, "A"),
    (0x05, "B"),
    (0x06, "C"),
    (0x07, "D"),
    (0x08, "E"),
    (0x09, "F"),
    (0x0a, "G"),
    (0x0b, "H"),
    (0x0c, "I"),
    (0x0d, "J"),
    (0x0e, "K"),
    (0x0f, "L"),
    (0x10, "M"),
    (0x11, "N"),
    (0x12, "O"),
    (0x13, "P"),
    (0x14, "Q"),
    (0x15, "R"),
    (0x16, "S"),
    (0x17, "T"),
    (0x18, "U"),
    (0x19, "V"),
    (0x1a, "W"),
    (0x1b, "X"),
    (0x1c, "Y"),
    (0x1d, "Z"),
    (0x1e, "1"),
    (0x1f, "2"),
    (0x20, "3"),
    (0x21, "4"),
    (0x22, "5"),
    (0x23, "6"),
    (0x24, "7"),
    (0x25, "8"),
    (0x26, "9"),
    (0x27, "0"),
    (0x28, "Enter"),
    (0x29, "Esc"),
    (0x2a, "Backspace"),
    (0x2b, "Tab"),
    (0x2c, "Space"),
    (0x2d, "-"),
    (0x2e, "="),
    (0x2f, "["),
    (0x30, "]"),
    (0x31, "\\"),
    (0x32, "# (ISO)"),
    (0x33, ";"),
    (0x34, "'"),
    (0x35, "`"),
    (0x36, ","),
    (0x37, "."),
    (0x38, "/"),
    (0x39, "CapsLock"),
    (0x3a, "F1"),
    (0x3b, "F2"),
    (0x3c, "F3"),
    (0x3d, "F4"),
    (0x3e, "F5"),
    (0x3f, "F6"),
    (0x40, "F7"),
    (0x41, "F8"),
    (0x42, "F9"),
    (0x43, "F10"),
    (0x44, "F11"),
    (0x45, "F12"),
    (0x46, "PrintScreen"),
    (0x47, "ScrollLock"),
    (0x48, "Pause"),
    (0x49, "Insert"),
    (0x4a, "Home"),
    (0x4b, "PgUp"),
    (0x4c, "Delete"),
    (0x4d, "End"),
    (0x4e, "PgDn"),
    (0x4f, "→"),
    (0x50, "←"),
    (0x51, "↓"),
    (0x52, "↑"),
    (0x53, "NumLock"),
    (0x54, "Num /"),
    (0x55, "Num *"),
    (0x56, "Num -"),
    (0x57, "Num +"),
    (0x58, "Num Enter"),
    (0x59, "Num 1"),
    (0x5a, "Num 2"),
    (0x5b, "Num 3"),
    (0x5c, "Num 4"),
    (0x5d, "Num 5"),
    (0x5e, "Num 6"),
    (0x5f, "Num 7"),
    (0x60, "Num 8"),
    (0x61, "Num 9"),
    (0x62, "Num 0"),
    (0x63, "Num ."),
    (0x64, "\\ (ISO)"),
    (0x65, "Menu"),
    (0x68, "F13"),
    (0x69, "F14"),
    (0x6a, "F15"),
    (0x6b, "F16"),
    (0x6c, "F17"),
    (0x6d, "F18"),
    (0x6e, "F19"),
    (0x6f, "F20"),
    (0x70, "F21"),
    (0x71, "F22"),
    (0x72, "F23"),
    (0x73, "F24"),
    (0x87, "/? (ABNT2)"),
];

/// Media (consumer page) usages: `(usage, name)`. Stored big-endian in
/// bytes 2..4 of a type-`0x02` entry.
pub const MEDIA_USAGES: &[(u16, &str)] = &[
    (0x0cd, "Play/Pause"),
    (0x0b7, "Stop"),
    (0x0b6, "Previous track"),
    (0x0b5, "Next track"),
    (0x0e9, "Volume up"),
    (0x0ea, "Volume down"),
    (0x0e2, "Mute"),
    (0x06f, "Screen brightness up"),
    (0x070, "Screen brightness down"),
    (0x183, "Media player"),
    (0x18a, "Email"),
    (0x192, "Calculator"),
    (0x194, "My computer"),
    (0x221, "Search"),
    (0x223, "Browser home"),
    (0x224, "Browser back"),
    (0x225, "Browser forward"),
    (0x226, "Browser stop"),
    (0x227, "Browser refresh"),
    (0x22a, "Favorites"),
];

/// Mouse actions (type `0x01`).
pub const MOUSE_ACTIONS: &[NamedBytes] = &[
    NamedBytes {
        bytes: [0x01, 0x01, 0x01, 0x00],
        name: "Left click",
    },
    NamedBytes {
        bytes: [0x01, 0x02, 0x01, 0x00],
        name: "Right click",
    },
    NamedBytes {
        bytes: [0x01, 0x03, 0x01, 0x00],
        name: "Middle click",
    },
    NamedBytes {
        bytes: [0x01, 0x04, 0x01, 0x00],
        name: "Forward (mouse)",
    },
    NamedBytes {
        bytes: [0x01, 0x05, 0x01, 0x00],
        name: "Back (mouse)",
    },
    NamedBytes {
        bytes: [0x01, 0x01, 0x02, 0x00],
        name: "Double click",
    },
    NamedBytes {
        bytes: [0x01, 0x08, 0x00, 0x00],
        name: "Scroll up",
    },
    NamedBytes {
        bytes: [0x01, 0x09, 0x00, 0x00],
        name: "Scroll down",
    },
];

/// Preset keyboard combos (type `0x00`, usage in byte 2).
pub const COMMAND_PRESETS: &[NamedBytes] = &[
    NamedBytes {
        bytes: [0x00, 0x04, 0x3d, 0x00],
        name: "Close window (Alt+F4)",
    },
    NamedBytes {
        bytes: [0x00, 0x08, 0x0f, 0x00],
        name: "Lock computer (Win+L)",
    },
    NamedBytes {
        bytes: [0x00, 0x08, 0x15, 0x00],
        name: "Run (Win+R)",
    },
    NamedBytes {
        bytes: [0x00, 0x08, 0x07, 0x00],
        name: "Show desktop (Win+D)",
    },
    NamedBytes {
        bytes: [0x00, 0x01, 0x2e, 0x00],
        name: "Zoom in (Ctrl+=)",
    },
    NamedBytes {
        bytes: [0x00, 0x01, 0x2d, 0x00],
        name: "Zoom out (Ctrl+-)",
    },
    NamedBytes {
        bytes: [0x00, 0x05, 0x4c, 0x00],
        name: "Task manager (Ctrl+Alt+Del)",
    },
    NamedBytes {
        bytes: [0x00, 0x01, 0x1d, 0x00],
        name: "Undo (Ctrl+Z)",
    },
    NamedBytes {
        bytes: [0x00, 0x01, 0x16, 0x00],
        name: "Save (Ctrl+S)",
    },
];

/// Special firmware functions (types `0x07`/`0x08`).
pub const SPECIAL_FUNCTIONS: &[NamedBytes] = &[
    NamedBytes {
        bytes: [0x07, 0x00, 0x00, 0x01],
        name: "Lock Win key",
    },
    NamedBytes {
        bytes: [0x07, 0x00, 0x00, 0x02],
        name: "Lock keyboard",
    },
    NamedBytes {
        bytes: [0x07, 0x00, 0x00, 0x04],
        name: "Factory reset (hold)",
    },
    NamedBytes {
        bytes: [0x07, 0x00, 0x00, 0x18],
        name: "Windows mode",
    },
    NamedBytes {
        bytes: [0x08, 0x00, 0x00, 0x00],
        name: "Next light effect",
    },
    NamedBytes {
        bytes: [0x08, 0x03, 0x01, 0x00],
        name: "LED brightness up",
    },
    NamedBytes {
        bytes: [0x08, 0x03, 0x02, 0x00],
        name: "LED brightness down",
    },
    NamedBytes {
        bytes: [0x08, 0x04, 0x01, 0x00],
        name: "Effect speed up",
    },
    NamedBytes {
        bytes: [0x08, 0x04, 0x02, 0x00],
        name: "Effect speed down",
    },
];

pub fn hid_name(usage: u8) -> Option<&'static str> {
    HID_USAGES
        .iter()
        .find(|(u, _)| *u == usage)
        .map(|(_, n)| *n)
}

pub fn media_name(usage: u16) -> Option<&'static str> {
    MEDIA_USAGES
        .iter()
        .find(|(u, _)| *u == usage)
        .map(|(_, n)| *n)
}

pub fn mouse_name(bytes: [u8; 4]) -> Option<&'static str> {
    MOUSE_ACTIONS
        .iter()
        .find(|e| e.bytes == bytes)
        .map(|e| e.name)
}

pub fn command_preset_name(bytes: [u8; 4]) -> Option<&'static str> {
    COMMAND_PRESETS
        .iter()
        .find(|e| e.bytes == bytes)
        .map(|e| e.name)
}

pub fn special_name(bytes: [u8; 4]) -> Option<&'static str> {
    SPECIAL_FUNCTIONS
        .iter()
        .find(|e| e.bytes == bytes)
        .map(|e| e.name)
}
