//! Physical layout of the AULA F75 (ANSI version).
//!
//! Positions are in key units: `1.0` is the pitch of one standard (1u) key,
//! the origin is top-left, and a 1u key is `1.0 x 1.0`. Cluster gaps are
//! empty space between keys. See `docs/layout.md` for the drawing, the
//! sources behind this table, and what is still uncertain.
//!
//! Coordinates are normalized from measured key positions in product
//! photos: exact cluster gaps and the knob diameter are approximate.

/// Identifies a physical key on the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyId {
    Esc,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Grave,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    Num0,
    Minus,
    Equal,
    Backspace,
    Delete,
    Tab,
    Q,
    W,
    E,
    R,
    T,
    Y,
    U,
    I,
    O,
    P,
    LeftBracket,
    RightBracket,
    Backslash,
    PageUp,
    CapsLock,
    A,
    S,
    D,
    F,
    G,
    H,
    J,
    K,
    L,
    Semicolon,
    Apostrophe,
    Enter,
    PageDown,
    LeftShift,
    Z,
    X,
    C,
    V,
    B,
    N,
    M,
    Comma,
    Period,
    Slash,
    RightShift,
    UpArrow,
    End,
    LeftControl,
    LeftGui,
    LeftAlt,
    Space,
    Fn,
    RightControl,
    LeftArrow,
    DownArrow,
    RightArrow,
}

/// One physical key. `x`/`y` is its top-left corner, in key units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub id: KeyId,
    pub label: &'static str,
    /// USB HID usage ID, keyboard/keypad page `0x07` (e.g. Space is `0x2C`).
    /// `0` means the key has no usage on that page: the physical Fn key,
    /// which the firmware handles itself. Fn is still addressable by its
    /// LED index in per-key lighting packets.
    pub usage: u8,
    /// LED index on the F75 dongle (column-major scanning order; Space
    /// is 35, U is 44, Fn is 53). This is the address realtime `0x88`
    /// per-key packets and the keymap matrix use. Every F75 key has one.
    pub led: u8,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Key {
    /// Whether this key has a HID usage (the Fn key does not).
    pub fn has_usage(&self) -> bool {
        self.usage != 0
    }
}

/// The rotary knob in the top-right corner. `x`/`y` is the top-left of its
/// bounding square and `d` its diameter, in key units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knob {
    pub x: f32,
    pub y: f32,
    pub d: f32,
}

/// A keyboard's physical layout: its keys, optional knob, and bounds.
/// The bounds are in the same key units as [`Key`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub keys: &'static [Key],
    pub knob: Option<Knob>,
    pub width: f32,
    pub height: f32,
}

impl Layout {
    /// The key with this ID, if this layout has it.
    pub fn key(&self, id: KeyId) -> Option<&'static Key> {
        self.keys.iter().find(|k| k.id == id)
    }

    /// The addressable key with this HID usage, if any. Usage `0`
    /// (no usage, e.g. the Fn key) never matches.
    pub fn by_usage(&self, usage: u8) -> Option<&'static Key> {
        if usage == 0 {
            return None;
        }
        self.keys.iter().find(|k| k.usage == usage)
    }

    /// The key with this LED index, if this layout has it.
    pub fn by_led(&self, led: u8) -> Option<&'static Key> {
        self.keys.iter().find(|k| k.led == led)
    }
}

const fn key(id: KeyId, label: &'static str, usage: u8, led: u8, x: f32, y: f32, w: f32) -> Key {
    Key {
        id,
        label,
        usage,
        led,
        x,
        y,
        w,
        h: 1.0,
    }
}

/// The ANSI AULA F75: 80 keys plus the knob. The right-hand column is
/// Delete, PageUp, PageDown and End, from the number row down; Up sits
/// left of End in the Shift row, and the bottom row has no Right Alt —
/// Fn follows the spacebar. The F-row is set `0.25u` above the number
/// row, and F keys are grouped in fours with `0.25u` gaps. Width and
/// height include all cluster gaps and the knob.
pub const F75_ANSI: Layout = Layout {
    keys: &[
        // Function row (y = 0): Esc, F1-F12 in groups of four, then the knob.
        key(KeyId::Esc, "Esc", 0x29, 0, 0.0, 0.0, 1.0),
        key(KeyId::F1, "F1", 0x3A, 12, 2.0, 0.0, 1.0),
        key(KeyId::F2, "F2", 0x3B, 18, 3.0, 0.0, 1.0),
        key(KeyId::F3, "F3", 0x3C, 24, 4.0, 0.0, 1.0),
        key(KeyId::F4, "F4", 0x3D, 30, 5.0, 0.0, 1.0),
        key(KeyId::F5, "F5", 0x3E, 36, 6.25, 0.0, 1.0),
        key(KeyId::F6, "F6", 0x3F, 42, 7.25, 0.0, 1.0),
        key(KeyId::F7, "F7", 0x40, 48, 8.25, 0.0, 1.0),
        key(KeyId::F8, "F8", 0x41, 54, 9.25, 0.0, 1.0),
        key(KeyId::F9, "F9", 0x42, 60, 10.5, 0.0, 1.0),
        key(KeyId::F10, "F10", 0x43, 66, 11.5, 0.0, 1.0),
        key(KeyId::F11, "F11", 0x44, 72, 12.5, 0.0, 1.0),
        key(KeyId::F12, "F12", 0x45, 78, 13.5, 0.0, 1.0),
        // Number row (y = 1.25).
        key(KeyId::Grave, "`~", 0x35, 1, 0.0, 1.25, 1.0),
        key(KeyId::Num1, "1", 0x1E, 7, 1.0, 1.25, 1.0),
        key(KeyId::Num2, "2", 0x1F, 13, 2.0, 1.25, 1.0),
        key(KeyId::Num3, "3", 0x20, 19, 3.0, 1.25, 1.0),
        key(KeyId::Num4, "4", 0x21, 25, 4.0, 1.25, 1.0),
        key(KeyId::Num5, "5", 0x22, 31, 5.0, 1.25, 1.0),
        key(KeyId::Num6, "6", 0x23, 37, 6.0, 1.25, 1.0),
        key(KeyId::Num7, "7", 0x24, 43, 7.0, 1.25, 1.0),
        key(KeyId::Num8, "8", 0x25, 49, 8.0, 1.25, 1.0),
        key(KeyId::Num9, "9", 0x26, 55, 9.0, 1.25, 1.0),
        key(KeyId::Num0, "0", 0x27, 61, 10.0, 1.25, 1.0),
        key(KeyId::Minus, "-", 0x2D, 67, 11.0, 1.25, 1.0),
        key(KeyId::Equal, "=", 0x2E, 73, 12.0, 1.25, 1.0),
        key(KeyId::Backspace, "Backspace", 0x2A, 79, 13.0, 1.25, 2.0),
        key(KeyId::Delete, "Delete", 0x4C, 85, 15.25, 1.25, 1.0),
        // Q row (y = 2.25).
        key(KeyId::Tab, "Tab", 0x2B, 2, 0.0, 2.25, 1.5),
        key(KeyId::Q, "Q", 0x14, 8, 1.5, 2.25, 1.0),
        key(KeyId::W, "W", 0x1A, 14, 2.5, 2.25, 1.0),
        key(KeyId::E, "E", 0x08, 20, 3.5, 2.25, 1.0),
        key(KeyId::R, "R", 0x15, 26, 4.5, 2.25, 1.0),
        key(KeyId::T, "T", 0x17, 32, 5.5, 2.25, 1.0),
        key(KeyId::Y, "Y", 0x1C, 38, 6.5, 2.25, 1.0),
        key(KeyId::U, "U", 0x18, 44, 7.5, 2.25, 1.0),
        key(KeyId::I, "I", 0x0C, 50, 8.5, 2.25, 1.0),
        key(KeyId::O, "O", 0x12, 56, 9.5, 2.25, 1.0),
        key(KeyId::P, "P", 0x13, 62, 10.5, 2.25, 1.0),
        key(KeyId::LeftBracket, "[", 0x2F, 68, 11.5, 2.25, 1.0),
        key(KeyId::RightBracket, "]", 0x30, 74, 12.5, 2.25, 1.0),
        key(KeyId::Backslash, "\\", 0x31, 80, 13.5, 2.25, 1.5),
        key(KeyId::PageUp, "PgUp", 0x4B, 86, 15.25, 2.25, 1.0),
        // A row (y = 3.25).
        key(KeyId::CapsLock, "Caps Lock", 0x39, 3, 0.0, 3.25, 1.75),
        key(KeyId::A, "A", 0x04, 9, 1.75, 3.25, 1.0),
        key(KeyId::S, "S", 0x16, 15, 2.75, 3.25, 1.0),
        key(KeyId::D, "D", 0x07, 21, 3.75, 3.25, 1.0),
        key(KeyId::F, "F", 0x09, 27, 4.75, 3.25, 1.0),
        key(KeyId::G, "G", 0x0A, 33, 5.75, 3.25, 1.0),
        key(KeyId::H, "H", 0x0B, 39, 6.75, 3.25, 1.0),
        key(KeyId::J, "J", 0x0D, 45, 7.75, 3.25, 1.0),
        key(KeyId::K, "K", 0x0E, 51, 8.75, 3.25, 1.0),
        key(KeyId::L, "L", 0x0F, 57, 9.75, 3.25, 1.0),
        key(KeyId::Semicolon, ";", 0x33, 63, 10.75, 3.25, 1.0),
        key(KeyId::Apostrophe, "'", 0x34, 69, 11.75, 3.25, 1.0),
        key(KeyId::Enter, "Enter", 0x28, 81, 12.75, 3.25, 2.25),
        key(KeyId::PageDown, "PgDn", 0x4E, 87, 15.25, 3.25, 1.0),
        // Shift row (y = 4.25). Up and End sit over the arrow cluster.
        key(KeyId::LeftShift, "Shift", 0xE1, 4, 0.0, 4.25, 2.25),
        key(KeyId::Z, "Z", 0x1D, 10, 2.25, 4.25, 1.0),
        key(KeyId::X, "X", 0x1B, 16, 3.25, 4.25, 1.0),
        key(KeyId::C, "C", 0x06, 22, 4.25, 4.25, 1.0),
        key(KeyId::V, "V", 0x19, 28, 5.25, 4.25, 1.0),
        key(KeyId::B, "B", 0x05, 34, 6.25, 4.25, 1.0),
        key(KeyId::N, "N", 0x11, 40, 7.25, 4.25, 1.0),
        key(KeyId::M, "M", 0x10, 46, 8.25, 4.25, 1.0),
        key(KeyId::Comma, ",", 0x36, 52, 9.25, 4.25, 1.0),
        key(KeyId::Period, ".", 0x37, 58, 10.25, 4.25, 1.0),
        key(KeyId::Slash, "/", 0x38, 64, 11.25, 4.25, 1.0),
        key(KeyId::RightShift, "Shift", 0xE5, 70, 12.25, 4.25, 1.75),
        key(KeyId::UpArrow, "Up", 0x52, 82, 14.25, 4.25, 1.0),
        key(KeyId::End, "End", 0x4D, 88, 15.25, 4.25, 1.0),
        // Bottom row (y = 5.25). No Right Alt: Fn follows the spacebar.
        key(KeyId::LeftControl, "Ctrl", 0xE0, 5, 0.0, 5.25, 1.25),
        key(KeyId::LeftGui, "Win", 0xE3, 11, 1.25, 5.25, 1.25),
        key(KeyId::LeftAlt, "Alt", 0xE2, 17, 2.5, 5.25, 1.25),
        key(KeyId::Space, "Space", 0x2C, 35, 3.75, 5.25, 6.25),
        key(KeyId::Fn, "Fn", 0, 53, 10.0, 5.25, 1.25),
        key(KeyId::RightControl, "Ctrl", 0xE4, 59, 11.25, 5.25, 1.25),
        key(KeyId::LeftArrow, "Left", 0x50, 77, 13.25, 5.25, 1.0),
        key(KeyId::DownArrow, "Down", 0x51, 83, 14.25, 5.25, 1.0),
        key(KeyId::RightArrow, "Right", 0x4F, 89, 15.25, 5.25, 1.0),
    ],
    knob: Some(Knob {
        x: 15.25,
        y: 0.0,
        d: 1.0,
    }),
    width: 16.25,
    height: 6.25,
};

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
