use crate::keycodes::COMMAND_PRESETS;
use crate::keycodes::FN_TYPE;
use crate::keycodes::HID_USAGES;
use crate::keycodes::MEDIA_USAGES;
use crate::keycodes::MODIFIERS;
use crate::keycodes::command_preset_name;
use crate::keycodes::hid_name;
use crate::keycodes::media_name;
use crate::keycodes::mouse_name;
use crate::keycodes::special_name;
use crate::layout::F75_ANSI;
use crate::layout::KeyId;
use crate::lighting::Rgb;
use crate::packet::Command;
use crate::packet::Packet;
use crate::transfer::get_request as build_get_request;
use crate::transfer::write_packets;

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

/// A mouse action (wire type `0x01`). The named variants are the
/// buttons and scrolls the OEM converter emits (`docs/protocol/oem/keymap.md`);
/// anything else carries its raw bytes so it round-trips exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAction {
    LeftClick,
    RightClick,
    MiddleClick,
    Forward,
    Back,
    DoubleClick,
    ScrollUp,
    ScrollDown,
    /// A mouse entry this crate does not name (mouse move and the
    /// unresolved minors included), kept verbatim.
    Raw([u8; 4]),
}

impl MouseAction {
    pub const fn from_bytes(b: [u8; 4]) -> Self {
        match b {
            [0x01, 0x01, 0x01, 0x00] => MouseAction::LeftClick,
            [0x01, 0x02, 0x01, 0x00] => MouseAction::RightClick,
            [0x01, 0x03, 0x01, 0x00] => MouseAction::MiddleClick,
            [0x01, 0x04, 0x01, 0x00] => MouseAction::Forward,
            [0x01, 0x05, 0x01, 0x00] => MouseAction::Back,
            [0x01, 0x01, 0x02, 0x00] => MouseAction::DoubleClick,
            [0x01, 0x08, 0x00, 0x00] => MouseAction::ScrollUp,
            [0x01, 0x09, 0x00, 0x00] => MouseAction::ScrollDown,
            _ => MouseAction::Raw(b),
        }
    }

    pub fn to_bytes(self) -> [u8; 4] {
        match self {
            MouseAction::LeftClick => [0x01, 0x01, 0x01, 0x00],
            MouseAction::RightClick => [0x01, 0x02, 0x01, 0x00],
            MouseAction::MiddleClick => [0x01, 0x03, 0x01, 0x00],
            MouseAction::Forward => [0x01, 0x04, 0x01, 0x00],
            MouseAction::Back => [0x01, 0x05, 0x01, 0x00],
            MouseAction::DoubleClick => [0x01, 0x01, 0x02, 0x00],
            MouseAction::ScrollUp => [0x01, 0x08, 0x00, 0x00],
            MouseAction::ScrollDown => [0x01, 0x09, 0x00, 0x00],
            MouseAction::Raw(b) => b,
        }
    }

    /// Human-readable name, e.g. `Left click`.
    pub fn display_name(self) -> String {
        match mouse_name(self.to_bytes()) {
            Some(name) => name.to_string(),
            None => {
                let b = self.to_bytes();
                format!("Mouse {:02x} {:02x} {:02x} {:02x}", b[0], b[1], b[2], b[3])
            }
        }
    }
}

/// One 4-byte keymap entry, decoded by its type byte. Every wire type in
/// `docs/protocol/oem/keymap.md` parses to a typed variant, and
/// `to_bytes(from_bytes(b)) == b` for every 4-byte value: bytes that do
/// not fit a typed form (a media entry with a nonzero byte 1, a system
/// entry with nonzero bytes 1-2, an unnamed mouse entry, an unknown
/// type byte) are kept verbatim as [`KeyAction::Unknown`] or
/// [`MouseAction::Raw`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    /// Type `0x00`, `00 00 00 00`: no function.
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
    /// Type `0x01`: a mouse button, click or scroll.
    Mouse(MouseAction),
    /// Type `0x02`, `02 00 hi lo`: a media (consumer page) usage,
    /// big-endian.
    Media(u16),
    /// Type `0x03`: a macro. `buffer_id_minus_one` is the stored byte 3
    /// (macro buffer ID - 1, patched by the OEM FillMatrix).
    Macro {
        mode: u8,
        count: u8,
        buffer_id_minus_one: u8,
    },
    /// Type `0x07`, `07 00 00 code`: a system function code. Known
    /// codes are named in [`KeyAction::display_name`]; factory codes
    /// the OEM never names stay typed here too.
    System(u8),
    /// Type `0x08`: a lighting function. Bytes 1-3 are the group,
    /// sub-code and direction/code.
    Lighting { group: u8, sub: u8, code: u8 },
    /// Type `0x0d`, `0d 00 00 00`: the Fn key itself.
    Fn,
    /// Type `0x0d`, `0d 01 00 00`: the Fn2 key.
    Fn2,
    /// Any 4 bytes that fit no typed form above, kept verbatim.
    Unknown([u8; 4]),
}

impl KeyAction {
    pub const DISABLED: Self = KeyAction::Disabled;
    pub const FN: Self = KeyAction::Fn;
    pub const FN2: Self = KeyAction::Fn2;

    pub const fn from_bytes(b: [u8; 4]) -> Self {
        match b {
            [0, 0, 0, 0] => KeyAction::Disabled,
            [0, modifiers, first, second] => KeyAction::Keyboard {
                modifiers,
                first,
                second,
            },
            [1, _, _, _] => KeyAction::Mouse(MouseAction::from_bytes(b)),
            [2, 0, hi, lo] => KeyAction::Media(u16::from_be_bytes([hi, lo])),
            [3, mode, count, buffer_id_minus_one] => KeyAction::Macro {
                mode,
                count,
                buffer_id_minus_one,
            },
            [7, 0, 0, code] => KeyAction::System(code),
            [8, group, sub, code] => KeyAction::Lighting { group, sub, code },
            [FN_TYPE, 0, 0, 0] => KeyAction::Fn,
            [FN_TYPE, 1, 0, 0] => KeyAction::Fn2,
            _ => KeyAction::Unknown(b),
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
            KeyAction::Mouse(action) => action.to_bytes(),
            KeyAction::Media(u) => [2, 0, (u >> 8) as u8, (u & 0xff) as u8],
            KeyAction::Macro {
                mode,
                count,
                buffer_id_minus_one,
            } => [3, mode, count, buffer_id_minus_one],
            KeyAction::System(code) => [7, 0, 0, code],
            KeyAction::Lighting { group, sub, code } => [8, group, sub, code],
            KeyAction::Fn => [FN_TYPE, 0, 0, 0],
            KeyAction::Fn2 => [FN_TYPE, 1, 0, 0],
            KeyAction::Unknown(b) => b,
        }
    }

    /// A plain key press: HID usage in byte 3.
    pub const fn keyboard(usage: u8) -> Self {
        KeyAction::Keyboard {
            modifiers: 0,
            first: 0,
            second: usage,
        }
    }

    /// A key press with modifiers: usage in byte 3, as the editor writes it.
    pub const fn keyboard_with_modifiers(modifiers: u8, usage: u8) -> Self {
        KeyAction::Keyboard {
            modifiers,
            first: 0,
            second: usage,
        }
    }

    /// A modifier key on its own: `00 mod 00 00`.
    pub const fn modifier_only(modifiers: u8) -> Self {
        KeyAction::Keyboard {
            modifiers,
            first: 0,
            second: 0,
        }
    }

    pub const fn mouse(action: MouseAction) -> Self {
        KeyAction::Mouse(action)
    }

    pub const fn media(usage: u16) -> Self {
        KeyAction::Media(usage)
    }

    /// A macro entry. `buffer_id_minus_one` is the stored wire byte
    /// (macro buffer ID - 1).
    pub const fn macro_entry(mode: u8, count: u8, buffer_id_minus_one: u8) -> Self {
        KeyAction::Macro {
            mode,
            count,
            buffer_id_minus_one,
        }
    }

    pub const fn system(code: u8) -> Self {
        KeyAction::System(code)
    }

    pub const fn lighting(group: u8, sub: u8, code: u8) -> Self {
        KeyAction::Lighting { group, sub, code }
    }

    /// Whether this entry is an Fn/Fn2 key itself.
    pub fn is_fn(&self) -> bool {
        matches!(self, KeyAction::Fn | KeyAction::Fn2)
    }

    /// Human-readable name for a UI list, reusing the names in
    /// `keycodes` (HID usages, modifiers, media, mouse, command
    /// presets, special functions). Unnamed values name their type
    /// and bytes/code so nothing reads as a different action.
    pub fn display_name(self) -> String {
        match self {
            KeyAction::Disabled => "Disabled".to_string(),
            KeyAction::Keyboard {
                modifiers,
                first,
                second,
            } => {
                if let Some(name) = command_preset_name(self.to_bytes()) {
                    return name.to_string();
                }
                let mut parts: Vec<String> = Vec::new();
                for (bit, name) in MODIFIERS {
                    if modifiers & bit != 0 {
                        parts.push(name.to_string());
                    }
                }
                for usage in [first, second] {
                    if usage != 0 {
                        parts.push(match hid_name(usage) {
                            Some(name) => name.to_string(),
                            None => format!("0x{usage:02x}"),
                        });
                    }
                }
                if parts.is_empty() {
                    // Only reachable for a hand-built `00 00 00 00` keyboard
                    // entry; parsed zero entries are `Disabled`.
                    "Keyboard (none)".to_string()
                } else {
                    parts.join("+")
                }
            }
            KeyAction::Mouse(action) => action.display_name(),
            KeyAction::Media(usage) => match media_name(usage) {
                Some(name) => name.to_string(),
                None => format!("Media usage 0x{usage:03x}"),
            },
            KeyAction::Macro {
                mode,
                count,
                buffer_id_minus_one,
            } => format!(
                "Macro {} (mode {mode}, count {count})",
                u16::from(buffer_id_minus_one) + 1
            ),
            KeyAction::System(_) | KeyAction::Lighting { .. } => {
                match special_name(self.to_bytes()) {
                    Some(name) => name.to_string(),
                    None => match self {
                        KeyAction::System(code) => format!("System function 0x{code:02x}"),
                        KeyAction::Lighting { group, sub, code } => {
                            format!("Lighting function group {group}, sub {sub}, code {code}")
                        }
                        _ => unreachable!("matched System/Lighting above"),
                    },
                }
            }
            KeyAction::Fn => "Fn".to_string(),
            KeyAction::Fn2 => "Fn2".to_string(),
            KeyAction::Unknown(b) => {
                format!(
                    "Unknown {:02x} {:02x} {:02x} {:02x}",
                    b[0], b[1], b[2], b[3]
                )
            }
        }
    }
}

/// Category of an assignable action, for grouping a picker UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionCategory {
    Keyboard,
    Mouse,
    Media,
    Command,
    System,
}

/// One action a UI can offer for assignment, with its display name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssignableAction {
    pub action: KeyAction,
    pub name: &'static str,
    pub category: ActionCategory,
}

/// The mouse buttons the OEM dialog offers (the first five converter
/// rows in `docs/protocol/oem/keymap.md`); double-click and scrolls
/// convert but are not offered there.
const OFFERED_MOUSE: [(MouseAction, &str); 5] = [
    (MouseAction::LeftClick, "Left click"),
    (MouseAction::MiddleClick, "Middle click"),
    (MouseAction::RightClick, "Right click"),
    (MouseAction::Forward, "Forward (mouse)"),
    (MouseAction::Back, "Back (mouse)"),
];

/// The media usages the OEM dialog offers (14 of the converter rows).
const OFFERED_MEDIA: [u16; 14] = [
    0x0cd, 0x0b7, 0x0b6, 0x0b5, 0x0e9, 0x0ea, 0x0e2, 0x06f, 0x070, 0x18a, 0x192, 0x194, 0x223,
    0x22a,
];

/// The system functions the OEM dialog offers as command presets.
const OFFERED_SYSTEM: [(u8, &str); 3] = [
    (0x01, "Lock Win key"),
    (0x02, "Lock keyboard"),
    (0x04, "Factory reset (hold)"),
];

const fn offered_media_name(usage: u16) -> &'static str {
    let mut i = 0;
    while i < MEDIA_USAGES.len() {
        if MEDIA_USAGES[i].0 == usage {
            return MEDIA_USAGES[i].1;
        }
        i += 1;
    }
    ""
}

/// Every assignable action: all single HID usages and modifier-only
/// keys from the `keycodes` tables, plus the OEM dialog's preset
/// table (`docs/protocol/oem/keymap.md`: 5 mouse buttons, 14 media
/// functions, 9 command combos, Disable, and the 3 system presets).
/// Lighting functions and factory-only system codes are not offered
/// by the OEM dialog, so they are not here; they still parse and
/// display. Built as a constant from the `keycodes` tables so the
/// names stay in one place.
pub const ASSIGNABLE_ACTIONS: &[AssignableAction] = &build_assignable_actions();

const ASSIGNABLE_COUNT: usize = HID_USAGES.len()
    + MODIFIERS.len()
    + OFFERED_MOUSE.len()
    + OFFERED_MEDIA.len()
    + COMMAND_PRESETS.len()
    + OFFERED_SYSTEM.len()
    + 1;

const fn build_assignable_actions() -> [AssignableAction; ASSIGNABLE_COUNT] {
    let mut out = [AssignableAction {
        action: KeyAction::Disabled,
        name: "",
        category: ActionCategory::Command,
    }; ASSIGNABLE_COUNT];
    let mut i = 0;
    while i < HID_USAGES.len() {
        out[i] = AssignableAction {
            action: KeyAction::keyboard(HID_USAGES[i].0),
            name: HID_USAGES[i].1,
            category: ActionCategory::Keyboard,
        };
        i += 1;
    }
    let mut j = 0;
    while j < MODIFIERS.len() {
        out[i] = AssignableAction {
            action: KeyAction::modifier_only(MODIFIERS[j].0),
            name: MODIFIERS[j].1,
            category: ActionCategory::Keyboard,
        };
        i += 1;
        j += 1;
    }
    let mut j = 0;
    while j < OFFERED_MOUSE.len() {
        out[i] = AssignableAction {
            action: KeyAction::Mouse(OFFERED_MOUSE[j].0),
            name: OFFERED_MOUSE[j].1,
            category: ActionCategory::Mouse,
        };
        i += 1;
        j += 1;
    }
    let mut j = 0;
    while j < OFFERED_MEDIA.len() {
        out[i] = AssignableAction {
            action: KeyAction::Media(OFFERED_MEDIA[j]),
            name: offered_media_name(OFFERED_MEDIA[j]),
            category: ActionCategory::Media,
        };
        i += 1;
        j += 1;
    }
    let mut j = 0;
    while j < COMMAND_PRESETS.len() {
        out[i] = AssignableAction {
            action: KeyAction::from_bytes(COMMAND_PRESETS[j].bytes),
            name: COMMAND_PRESETS[j].name,
            category: ActionCategory::Command,
        };
        i += 1;
        j += 1;
    }
    let mut j = 0;
    while j < OFFERED_SYSTEM.len() {
        out[i] = AssignableAction {
            action: KeyAction::System(OFFERED_SYSTEM[j].0),
            name: OFFERED_SYSTEM[j].1,
            category: ActionCategory::System,
        };
        i += 1;
        j += 1;
    }
    out[i] = AssignableAction {
        action: KeyAction::Disabled,
        name: "Disable",
        category: ActionCategory::Command,
    };
    out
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
    /// The request packet that starts reading this layer (`0x41` get,
    /// sub-mode = layer). Sending it is the caller's job; see
    /// `transfer::read_step` for reassembling the reply.
    pub fn get_request(layer: Layer) -> Packet {
        build_get_request(Command::GetMatrix, layer.sub())
    }

    /// Parses the reassembled `0x41` get reply payload for one layer:
    /// 126 entries of 4 bytes. See `docs/protocol/keycodes.md`.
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

    /// The `0x01` set packet sequence that writes this whole layer:
    /// `encode()` cut into 14-byte packets with command `0x01` and
    /// sub-mode = layer, as `transfer::write_packets` frames them.
    /// Pure encoding only: nothing is sent here, and the caller acks
    /// each packet with `transfer::write_step` before sending the
    /// next. The OEM writes a 512-byte buffer (with a `00 00 5a a5`
    /// footer at entries 126-127); the block framed here is the
    /// 504-byte block the device actually replies with, so it is 36
    /// packets. See `docs/protocol/oem/keymap.md`.
    pub fn set_packets(&self, layer: Layer) -> Vec<Packet> {
        write_packets(Command::SetMatrix, layer.sub(), &self.encode())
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
    /// A table with every key off (black).
    pub fn all_off() -> Self {
        ColorTable {
            colors: [Rgb::default(); MATRIX_ENTRIES],
        }
    }

    /// The request packet that starts reading the color table for
    /// `group` (`Command::GetColors`, sub = `group`).
    pub fn get_request(group: u8) -> Packet {
        build_get_request(Command::GetColors, group)
    }

    /// The `Command::SetColors` packet sequence (sub = `group`)
    /// writing this table: 378 bytes, 27 packets. The device readback
    /// is a confirmed 378 bytes, while the OEM write buffer is 384
    /// bytes; see `docs/protocol/wireless.md` and
    /// `docs/protocol/oem/lighting.md`.
    pub fn set_packets(&self, group: u8) -> Vec<Packet> {
        write_packets(Command::SetColors, group, &self.encode())
    }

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
