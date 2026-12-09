use crate::keycodes::FN_TYPE;
use crate::layout::F75_ANSI;
use crate::layout::KeyId;
use crate::lighting::Rgb;

/// Entries in one keymap matrix block (and in the per-key color table).
pub const MATRIX_ENTRIES: usize = 126;
/// Bytes in one keymap matrix block: 126 entries of 4 bytes.
pub const MATRIX_LEN: usize = MATRIX_ENTRIES * 4;
/// Bytes in the per-key color table: 126 entries, stored planar (R, G, B planes).
pub const COLOR_TABLE_LEN: usize = MATRIX_ENTRIES * 3;
/// LED index of the physical Fn key.
pub const LED_FN: usize = 53;

/// Which keymap layer a matrix block holds. The layer is the sub-mode
/// of commands `0x01` (set) and `0x41` (get).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Layer {
    #[default]
    Normal,
    Fn,
}

impl Layer {
    pub fn sub(self) -> u8 {
        match self {
            Layer::Normal => 0,
            Layer::Fn => 1,
        }
    }

    pub fn from_sub(sub: u8) -> Option<Self> {
        match sub {
            0 => Some(Layer::Normal),
            1 => Some(Layer::Fn),
            _ => None,
        }
    }
}

/// One 4-byte keymap entry, decoded by its type byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    /// `00 00 00 00`.
    Disabled,
    /// Type `0x00`: modifier bitmask and up to two HID usages.
    /// Bytes 2 and 3 are kept in separate fields because both encodings
    /// occur in the wild: the editor writes a single usage in byte 3,
    /// preset combos write theirs in byte 2.
    Keyboard {
        modifiers: u8,
        first: u8,
        second: u8,
    },
    /// Type `0x01`: a mouse action, kept as its raw 4 bytes.
    Mouse([u8; 4]),
    /// Type `0x02`: a media (consumer page) usage.
    Media(u16),
    /// Type `0x03`: a macro. Format unknown; only the raw bytes are known.
    Macro([u8; 4]),
    /// Types `0x07`/`0x08`: a special firmware function, raw 4 bytes.
    Special([u8; 4]),
    /// Type `0x0d`: the Fn key itself.
    Fn,
    /// Any other entry, kept raw so nothing is lost.
    Other([u8; 4]),
}

impl KeyAction {
    pub const DISABLED: Self = KeyAction::Disabled;
    pub const FN: Self = KeyAction::Fn;

    pub fn from_bytes(b: [u8; 4]) -> Self {
        match b {
            [0, 0, 0, 0] => KeyAction::Disabled,
            [0, modifiers, first, second] => KeyAction::Keyboard {
                modifiers,
                first,
                second,
            },
            [1, _, _, _] => KeyAction::Mouse(b),
            [2, 0, hi, lo] => KeyAction::Media(u16::from_be_bytes([hi, lo])),
            [3, _, _, _] => KeyAction::Macro(b),
            [7, _, _, _] | [8, _, _, _] => KeyAction::Special(b),
            [FN_TYPE, 0, 0, 0] => KeyAction::Fn,
            _ => KeyAction::Other(b),
        }
    }

    pub fn to_bytes(self) -> [u8; 4] {
        match self {
            KeyAction::Disabled => [0, 0, 0, 0],
            KeyAction::Keyboard {
                modifiers,
                first,
                second,
            } => [0, modifiers, first, second],
            KeyAction::Mouse(b) | KeyAction::Macro(b) | KeyAction::Special(b) => b,
            KeyAction::Media(u) => [2, 0, (u >> 8) as u8, (u & 0xff) as u8],
            KeyAction::Fn => [FN_TYPE, 0, 0, 0],
            KeyAction::Other(b) => b,
        }
    }

    /// A plain key press: HID usage in byte 3.
    pub fn keyboard(usage: u8) -> Self {
        KeyAction::Keyboard {
            modifiers: 0,
            first: 0,
            second: usage,
        }
    }

    /// A key press with modifiers: usage in byte 3, as the editor writes it.
    pub fn keyboard_with_modifiers(modifiers: u8, usage: u8) -> Self {
        KeyAction::Keyboard {
            modifiers,
            first: 0,
            second: usage,
        }
    }

    /// A modifier key on its own: `00 mod 00 00`.
    pub fn modifier_only(modifiers: u8) -> Self {
        KeyAction::Keyboard {
            modifiers,
            first: 0,
            second: 0,
        }
    }

    pub fn media(usage: u16) -> Self {
        KeyAction::Media(usage)
    }

    /// Whether this entry is the Fn key itself (not editable).
    pub fn is_fn(&self) -> bool {
        matches!(self, KeyAction::Fn)
    }
}

/// One keymap layer: 126 entries indexed by LED index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keymap {
    pub entries: [KeyAction; MATRIX_ENTRIES],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeymapError {
    Length(usize),
}

/// The per-key color table: 126 colors, stored planar on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorTable {
    pub colors: [Rgb; MATRIX_ENTRIES],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorTableError {
    Length(usize),
}

impl Keymap {
    pub fn parse(bytes: &[u8]) -> Result<Self, KeymapError> {
        let b: [u8; MATRIX_LEN] = bytes
            .try_into()
            .map_err(|_| KeymapError::Length(bytes.len()))?;
        let mut entries = [KeyAction::Disabled; MATRIX_ENTRIES];
        for (i, entry) in entries.iter_mut().enumerate() {
            *entry = KeyAction::from_bytes(b[i * 4..i * 4 + 4].try_into().unwrap_or([0; 4]));
        }
        Ok(Keymap { entries })
    }

    pub fn encode(&self) -> [u8; MATRIX_LEN] {
        let mut b = [0u8; MATRIX_LEN];
        for (i, entry) in self.entries.iter().enumerate() {
            b[i * 4..i * 4 + 4].copy_from_slice(&entry.to_bytes());
        }
        b
    }

    pub fn get(&self, led_index: usize) -> Option<&KeyAction> {
        self.entries.get(led_index)
    }

    pub fn set(&mut self, led_index: usize, action: KeyAction) -> bool {
        match self.entries.get_mut(led_index) {
            Some(e) => {
                *e = action;
                true
            }
            None => false,
        }
    }

    pub fn action_for_key(&self, key: KeyId) -> Option<&KeyAction> {
        led_index(key).and_then(|i| self.entries.get(i))
    }
}

impl ColorTable {
    pub fn parse(bytes: &[u8]) -> Result<Self, ColorTableError> {
        let b: [u8; COLOR_TABLE_LEN] = bytes
            .try_into()
            .map_err(|_| ColorTableError::Length(bytes.len()))?;
        let mut colors = [Rgb::default(); MATRIX_ENTRIES];
        for (i, c) in colors.iter_mut().enumerate() {
            *c = Rgb::new(b[i], b[MATRIX_ENTRIES + i], b[2 * MATRIX_ENTRIES + i]);
        }
        Ok(ColorTable { colors })
    }

    pub fn encode(&self) -> [u8; COLOR_TABLE_LEN] {
        let mut b = [0u8; COLOR_TABLE_LEN];
        for (i, c) in self.colors.iter().enumerate() {
            b[i] = c.r;
            b[MATRIX_ENTRIES + i] = c.g;
            b[2 * MATRIX_ENTRIES + i] = c.b;
        }
        b
    }

    pub fn get(&self, led_index: usize) -> Option<Rgb> {
        self.colors.get(led_index).copied()
    }

    pub fn set(&mut self, led_index: usize, color: Rgb) -> bool {
        match self.colors.get_mut(led_index) {
            Some(c) => {
                *c = color;
                true
            }
            None => false,
        }
    }
}

/// LED (matrix) index of a physical key, from the F75 scanning order.
/// The single source of truth is each key's `led` in the F75 layout.
pub fn led_index(key: KeyId) -> Option<usize> {
    F75_ANSI.key(key).map(|k| usize::from(k.led))
}

/// Physical key at an LED index, if that index has a key on the F75 ANSI board.
pub fn key_for_led(idx: usize) -> Option<KeyId> {
    u8::try_from(idx)
        .ok()
        .and_then(|led| F75_ANSI.by_led(led))
        .map(|k| k.id)
}

#[cfg(test)]
#[path = "keymap_tests.rs"]
mod tests;
