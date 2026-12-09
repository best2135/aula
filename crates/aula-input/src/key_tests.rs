use super::KEY_TABLE;
use super::key_event_from_raw;
use super::usage_for_evdev_code;
use crate::KeyEvent;

// Evdev codes below are from <linux/input-event-codes.h>; the
// expected values are USB HID keyboard usages (page 0x07).

#[test]
fn full_alphabet() {
    // KEY_Q..KEY_P, KEY_A..KEY_L, KEY_Z..KEY_M.
    let cases: &[(u16, u8)] = &[
        (16, 0x14),
        (17, 0x1A),
        (18, 0x08),
        (19, 0x15),
        (20, 0x17),
        (21, 0x1C),
        (22, 0x18),
        (23, 0x0C),
        (24, 0x12),
        (25, 0x13),
        (30, 0x04),
        (31, 0x16),
        (32, 0x07),
        (33, 0x09),
        (34, 0x0A),
        (35, 0x0B),
        (36, 0x0D),
        (37, 0x0E),
        (38, 0x0F),
        (44, 0x1D),
        (45, 0x1B),
        (46, 0x06),
        (47, 0x19),
        (48, 0x05),
        (49, 0x11),
        (50, 0x10),
    ];
    for &(code, usage) in cases {
        assert_eq!(usage_for_evdev_code(code), Some(usage), "code {code}");
    }
}

#[test]
fn digits_and_punctuation_row() {
    let cases: &[(u16, u8)] = &[
        (2, 0x1E),
        (3, 0x1F),
        (4, 0x20),
        (5, 0x21),
        (6, 0x22),
        (7, 0x23),
        (8, 0x24),
        (9, 0x25),
        (10, 0x26),
        (11, 0x27),
        (12, 0x2D),
        (13, 0x2E),
        (14, 0x2A),
        (26, 0x2F),
        (27, 0x30),
        (39, 0x33),
        (40, 0x34),
        (41, 0x35),
        (43, 0x31),
        (51, 0x36),
        (52, 0x37),
        (53, 0x38),
    ];
    for &(code, usage) in cases {
        assert_eq!(usage_for_evdev_code(code), Some(usage), "code {code}");
    }
}

#[test]
fn function_keys_f1_to_f12() {
    // F1..F10 are codes 59..=68; F11 and F12 are 87 and 88.
    for index in 0..10u16 {
        assert_eq!(
            usage_for_evdev_code(59 + index),
            Some(0x3A + index as u8),
            "F{}",
            index + 1
        );
    }
    assert_eq!(usage_for_evdev_code(87), Some(0x44)); // F11
    assert_eq!(usage_for_evdev_code(88), Some(0x45)); // F12
}

#[test]
fn arrows_modifiers_and_space() {
    let cases: &[(u16, u8)] = &[
        (57, 0x2C), // Space
        (103, 0x52),
        (108, 0x51),
        (105, 0x50),
        (106, 0x4F),
        (29, 0xE0),
        (42, 0xE1),
        (56, 0xE2),
        (125, 0xE3),
        (97, 0xE4),
        (54, 0xE5),
        (100, 0xE6),
        (126, 0xE7),
        (58, 0x39),
        (28, 0x28),
        (15, 0x2B),
        (1, 0x29),
    ];
    for &(code, usage) in cases {
        assert_eq!(usage_for_evdev_code(code), Some(usage), "code {code}");
    }
}

#[test]
fn navigation_cluster() {
    let cases: &[(u16, u8)] = &[
        (110, 0x49),
        (102, 0x4A),
        (104, 0x4B),
        (111, 0x4C),
        (107, 0x4D),
        (109, 0x4E),
        (99, 0x46),
        (70, 0x47),
        (119, 0x48),
    ];
    for &(code, usage) in cases {
        assert_eq!(usage_for_evdev_code(code), Some(usage), "code {code}");
    }
}

#[test]
fn table_is_sorted_with_unique_codes_and_usages() {
    // The binary search in `usage_for_evdev_code` relies on this.
    for pair in KEY_TABLE.windows(2) {
        assert!(pair[0].0 < pair[1].0, "codes out of order: {pair:?}");
    }
    let mut usages: Vec<u8> = KEY_TABLE.iter().map(|&(_, usage)| usage).collect();
    usages.sort_unstable();
    usages.dedup();
    assert_eq!(usages.len(), KEY_TABLE.len(), "duplicate HID usage");
    assert!(usages.iter().all(|&usage| usage != 0));
}

#[test]
fn unmapped_codes_have_no_usage() {
    // KEY_FN layer, consumer play/pause, mouse buttons, reserve.
    for code in [0u16, 85, 163, 272, 273, 330, 464, 1000] {
        assert_eq!(usage_for_evdev_code(code), None, "code {code}");
    }
}

#[test]
fn raw_events_become_down_and_up_only() {
    // EV_KEY = 1, KEY_A = 30.
    assert_eq!(
        key_event_from_raw(1, 30, 1),
        Some(KeyEvent {
            usage: 0x04,
            down: true
        })
    );
    assert_eq!(
        key_event_from_raw(1, 30, 0),
        Some(KeyEvent {
            usage: 0x04,
            down: false
        })
    );
    // Auto-repeat is dropped.
    assert_eq!(key_event_from_raw(1, 30, 2), None);
    // Not EV_KEY (e.g. EV_SYN = 0), and unknown codes are dropped.
    assert_eq!(key_event_from_raw(0, 0, 0), None);
    assert_eq!(key_event_from_raw(1, 272, 1), None);
}

#[test]
fn space_is_0x2c_down_and_up() {
    assert_eq!(
        key_event_from_raw(1, 57, 1),
        Some(KeyEvent {
            usage: 0x2C,
            down: true
        })
    );
    assert_eq!(
        key_event_from_raw(1, 57, 0),
        Some(KeyEvent {
            usage: 0x2C,
            down: false
        })
    );
}
