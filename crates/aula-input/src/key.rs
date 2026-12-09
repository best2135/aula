//! One key press, as a USB HID keyboard usage ID.
//!
//! Linux reports keys as evdev codes (`KEY_A`, `KEY_SPACE`, ...,
//! from `<linux/input-event-codes.h>`); the F75's lighting protocol
//! works in HID usage page `0x07` IDs. The table here is the whole
//! translation, for every key on a 75% board plus the numpad keys
//! some boards carry. Codes with no HID keyboard usage (mouse
//! buttons, consumer and system keys, the firmware-level `Fn`
//! layer) are absent from the table and ignored by the reader.

#[cfg(test)]
#[path = "key_tests.rs"]
mod tests;

/// A key going down or up.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct KeyEvent {
    /// USB HID keyboard usage ID (usage page `0x07`): `A` is
    /// `0x04`, `Space` is `0x2C`, `F1` is `0x3A`, and so on.
    pub usage: u8,
    /// `true` for a press, `false` for a release. Auto-repeat
    /// events are dropped by the reader, never reported.
    pub down: bool,
}

/// `EV_KEY` in `<linux/input.h>`.
const EV_KEY: u16 = 0x01;

/// Size of `struct input_event`: a `timeval` plus type, code and
/// value. 24 bytes on 64-bit Linux, 16 on 32-bit.
const EVENT_SIZE: usize = if cfg!(target_pointer_width = "64") {
    24
} else {
    16
};

/// (evdev code, HID usage ID), sorted by evdev code. The comments
/// name the evdev key (`KEY_*` from `input-event-codes.h`).
static KEY_TABLE: &[(u16, u8)] = &[
    (1, 0x29),   // KEY_ESC
    (2, 0x1E),   // KEY_1
    (3, 0x1F),   // KEY_2
    (4, 0x20),   // KEY_3
    (5, 0x21),   // KEY_4
    (6, 0x22),   // KEY_5
    (7, 0x23),   // KEY_6
    (8, 0x24),   // KEY_7
    (9, 0x25),   // KEY_8
    (10, 0x26),  // KEY_9
    (11, 0x27),  // KEY_0
    (12, 0x2D),  // KEY_MINUS
    (13, 0x2E),  // KEY_EQUAL
    (14, 0x2A),  // KEY_BACKSPACE
    (15, 0x2B),  // KEY_TAB
    (16, 0x14),  // KEY_Q
    (17, 0x1A),  // KEY_W
    (18, 0x08),  // KEY_E
    (19, 0x15),  // KEY_R
    (20, 0x17),  // KEY_T
    (21, 0x1C),  // KEY_Y
    (22, 0x18),  // KEY_U
    (23, 0x0C),  // KEY_I
    (24, 0x12),  // KEY_O
    (25, 0x13),  // KEY_P
    (26, 0x2F),  // KEY_LEFTBRACE
    (27, 0x30),  // KEY_RIGHTBRACE
    (28, 0x28),  // KEY_ENTER
    (29, 0xE0),  // KEY_LEFTCTRL
    (30, 0x04),  // KEY_A
    (31, 0x16),  // KEY_S
    (32, 0x07),  // KEY_D
    (33, 0x09),  // KEY_F
    (34, 0x0A),  // KEY_G
    (35, 0x0B),  // KEY_H
    (36, 0x0D),  // KEY_J
    (37, 0x0E),  // KEY_K
    (38, 0x0F),  // KEY_L
    (39, 0x33),  // KEY_SEMICOLON
    (40, 0x34),  // KEY_APOSTROPHE
    (41, 0x35),  // KEY_GRAVE
    (42, 0xE1),  // KEY_LEFTSHIFT
    (43, 0x31),  // KEY_BACKSLASH
    (44, 0x1D),  // KEY_Z
    (45, 0x1B),  // KEY_X
    (46, 0x06),  // KEY_C
    (47, 0x19),  // KEY_V
    (48, 0x05),  // KEY_B
    (49, 0x11),  // KEY_N
    (50, 0x10),  // KEY_M
    (51, 0x36),  // KEY_COMMA
    (52, 0x37),  // KEY_DOT
    (53, 0x38),  // KEY_SLASH
    (54, 0xE5),  // KEY_RIGHTSHIFT
    (55, 0x55),  // KEY_KPASTERISK
    (56, 0xE2),  // KEY_LEFTALT
    (57, 0x2C),  // KEY_SPACE
    (58, 0x39),  // KEY_CAPSLOCK
    (59, 0x3A),  // KEY_F1
    (60, 0x3B),  // KEY_F2
    (61, 0x3C),  // KEY_F3
    (62, 0x3D),  // KEY_F4
    (63, 0x3E),  // KEY_F5
    (64, 0x3F),  // KEY_F6
    (65, 0x40),  // KEY_F7
    (66, 0x41),  // KEY_F8
    (67, 0x42),  // KEY_F9
    (68, 0x43),  // KEY_F10
    (69, 0x53),  // KEY_NUMLOCK
    (70, 0x47),  // KEY_SCROLLLOCK
    (71, 0x5F),  // KEY_KP7
    (72, 0x60),  // KEY_KP8
    (73, 0x61),  // KEY_KP9
    (74, 0x56),  // KEY_KPMINUS
    (75, 0x5C),  // KEY_KP4
    (76, 0x5D),  // KEY_KP5
    (77, 0x5E),  // KEY_KP6
    (78, 0x57),  // KEY_KPPLUS
    (79, 0x59),  // KEY_KP1
    (80, 0x5A),  // KEY_KP2
    (81, 0x5B),  // KEY_KP3
    (82, 0x62),  // KEY_KP0
    (83, 0x63),  // KEY_KPDOT
    (86, 0x64),  // KEY_102ND (non-US extra key)
    (87, 0x44),  // KEY_F11
    (88, 0x45),  // KEY_F12
    (96, 0x58),  // KEY_KPENTER
    (97, 0xE4),  // KEY_RIGHTCTRL
    (98, 0x54),  // KEY_KPSLASH
    (99, 0x46),  // KEY_SYSRQ
    (100, 0xE6), // KEY_RIGHTALT
    (102, 0x4A), // KEY_HOME
    (103, 0x52), // KEY_UP
    (104, 0x4B), // KEY_PAGEUP
    (105, 0x50), // KEY_LEFT
    (106, 0x4F), // KEY_RIGHT
    (107, 0x4D), // KEY_END
    (108, 0x51), // KEY_DOWN
    (109, 0x4E), // KEY_PAGEDOWN
    (110, 0x49), // KEY_INSERT
    (111, 0x4C), // KEY_DELETE
    (117, 0x67), // KEY_KPEQUAL
    (119, 0x48), // KEY_PAUSE
    (125, 0xE3), // KEY_LEFTMETA
    (126, 0xE7), // KEY_RIGHTMETA
    (127, 0x65), // KEY_MENU / KEY_COMPOSE (Application)
    (191, 0x68), // KEY_F13
    (192, 0x69), // KEY_F14
    (193, 0x6A), // KEY_F15
    (194, 0x6B), // KEY_F16
    (195, 0x6C), // KEY_F17
    (196, 0x6D), // KEY_F18
    (197, 0x6E), // KEY_F19
    (198, 0x6F), // KEY_F20
    (199, 0x70), // KEY_F21
    (200, 0x71), // KEY_F22
    (201, 0x72), // KEY_F23
    (202, 0x73), // KEY_F24
];

/// The HID keyboard usage ID for an evdev key code, or `None` when
/// the code has no HID keyboard usage (mouse buttons, consumer
/// keys, `Fn`, ...).
pub fn usage_for_evdev_code(code: u16) -> Option<u8> {
    KEY_TABLE
        .binary_search_by_key(&code, |(evdev, _)| *evdev)
        .ok()
        .map(|index| KEY_TABLE[index].1)
}

/// One raw evdev event as a [`KeyEvent`]: only `EV_KEY` presses
/// and releases of keys in the table survive. Auto-repeat
/// (`value == 2`) and every other type or code are `None`.
pub(crate) fn key_event_from_raw(kind: u16, code: u16, value: i32) -> Option<KeyEvent> {
    if kind != EV_KEY {
        return None;
    }
    let down = match value {
        1 => true,
        0 => false,
        _ => return None,
    };
    let usage = usage_for_evdev_code(code)?;
    Some(KeyEvent { usage, down })
}

/// Feed every whole `input_event` in `buf` to `on_key`. A trailing
/// partial record is ignored; the reader buffer is sized to a
/// whole number of records.
pub(crate) fn for_each_key_event(buf: &[u8], mut on_key: impl FnMut(KeyEvent)) {
    for record in buf.as_chunks::<EVENT_SIZE>().0 {
        let base = EVENT_SIZE - 8;
        let kind = u16::from_ne_bytes([record[base], record[base + 1]]);
        let code = u16::from_ne_bytes([record[base + 2], record[base + 3]]);
        let value = i32::from_ne_bytes([
            record[base + 4],
            record[base + 5],
            record[base + 6],
            record[base + 7],
        ]);
        if let Some(event) = key_event_from_raw(kind, code, value) {
            on_key(event);
        }
    }
}
