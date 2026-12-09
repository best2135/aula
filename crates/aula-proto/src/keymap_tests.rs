#![allow(clippy::unwrap_used)]

use super::*;
use crate::layout::F75_ANSI;

// Real F75 readbacks (research/f75-readback.md).
const MATRIX0_HEX: &str = concat!(
    "00000029000000350000002b000000390002000000010000000000000000001e",
    "00000014000000040000001d000800000000003a0000001f0000001a00000016",
    "0000001b000400000000003b0000002000000008000000070000000600000000",
    "0000003c00000021000000150000000900000019000000000000003d00000022",
    "000000170000000a000000050000002c0000003e000000230000001c0000000b",
    "00000011000000000000003f00000024000000180000000d0000001000000000",
    "00000040000000250000000c0000000e000000360d0000000000004100000026",
    "000000120000000f000000370010000000000042000000270000001300000033",
    "0000003800000000000000430000002d0000002f000000340020000000000000",
    "000000440000002e00000030000000320000006400000050000000450000002a",
    "000000310000002800000052000000510700001d0000004c0000004b0000004e",
    "0000004d0000004f000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "000000000000000000000000000000000000000000000000"
);

const MATRIX1_HEX: &str = concat!(
    "0700000407000008080200000000000008000001000000000000000007000005",
    "0700001900000000000000000700000102000223070000060700001800000000",
    "00000000000000000200018a070000070700001a000000000000000000000000",
    "0004002b00000000000000000000000000000000000000000008000800000000",
    "000000000700000a070000110000000008030200000000000000000000000000",
    "0000000000000000080301000000000000000046000000000000000000000000",
    "020000b6000000000000004700000000000000000d000000020000cd00000000",
    "00000048000000000000000000000000020000b5000000000000000000000000",
    "0000000000000000020000e20000000000000000000000000000000000000000",
    "020000ea0000000000000000000000000000000008040200020000e900000000",
    "0800000000000000080301000803020000000000000000490000000000000000",
    "0000004a08040100000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "000000000000000000000000000000000000000000000000"
);

const COLORS_HEX: &str = concat!(
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "00000000000000000000000000000000000000000000000000000000ff000000",
    "0000000000ff00000000ffff0000000000ff0000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000",
    "000000000000000000ff00000000ffff0000000000ff00000000000000000000",
    "0000000000000000000000000000000000000000000000000000"
);

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn normal_layer_matches_readback() {
    let km = Keymap::parse(&unhex(MATRIX0_HEX)).unwrap();
    assert_eq!(km.get(0), Some(&KeyAction::keyboard(0x29))); // Esc
    assert_eq!(km.get(1), Some(&KeyAction::keyboard(0x35))); // Grave
    assert_eq!(km.get(35), Some(&KeyAction::keyboard(0x2c))); // Space
    assert_eq!(
        km.get(4),
        Some(&KeyAction::modifier_only(0x02)) // Left Shift alone
    );
    assert_eq!(
        km.get(11),
        Some(&KeyAction::modifier_only(0x08)) // Left Win alone
    );
    assert_eq!(km.get(53), Some(&KeyAction::Fn));
    assert_eq!(km.get(6), Some(&KeyAction::Disabled));
    assert_eq!(km.get(75), Some(&KeyAction::keyboard(0x32)));
    assert_eq!(km.get(76), Some(&KeyAction::keyboard(0x64)));
    assert_eq!(
        km.get(84),
        Some(&KeyAction::Special([0x07, 0x00, 0x00, 0x1d]))
    );
    assert_eq!(km.get(126), None);
}

#[test]
fn fn_layer_matches_readback() {
    let km = Keymap::parse(&unhex(MATRIX1_HEX)).unwrap();
    assert_eq!(
        km.get(0),
        Some(&KeyAction::Special([0x07, 0x00, 0x00, 0x04]))
    );
    assert_eq!(km.get(12), Some(&KeyAction::Media(0x0223)));
    assert_eq!(
        km.get(36),
        Some(&KeyAction::Special([0x08, 0x03, 0x02, 0x00]))
    );
    assert_eq!(km.get(54), Some(&KeyAction::Media(0x00cd)));
    assert_eq!(km.get(53), Some(&KeyAction::Fn));
    assert_eq!(km.get(3), Some(&KeyAction::Disabled));
}

#[test]
fn keymaps_round_trip() {
    for hex in [MATRIX0_HEX, MATRIX1_HEX] {
        let bytes = unhex(hex);
        let km = Keymap::parse(&bytes).unwrap();
        assert_eq!(&km.encode()[..], &bytes[..]);
    }
    assert_eq!(
        Keymap::parse(&unhex(MATRIX0_HEX)[..100]),
        Err(KeymapError::Length(100))
    );
}

#[test]
fn key_action_encodings() {
    assert_eq!(KeyAction::keyboard(0x04).to_bytes(), [0, 0, 0, 0x04]);
    assert_eq!(
        KeyAction::keyboard_with_modifiers(0x05, 0x3d).to_bytes(),
        [0, 0x05, 0, 0x3d]
    );
    assert_eq!(KeyAction::modifier_only(0x02).to_bytes(), [0, 0x02, 0, 0]);
    assert_eq!(KeyAction::media(0x0223).to_bytes(), [2, 0, 0x02, 0x23]);
    assert_eq!(KeyAction::Fn.to_bytes(), [0x0d, 0, 0, 0]);
    assert_eq!(KeyAction::Disabled.to_bytes(), [0, 0, 0, 0]);
    // Preset combo form (usage in byte 2) parses and re-encodes exactly.
    let alt_f4 = KeyAction::from_bytes([0, 0x04, 0x3d, 0]);
    assert_eq!(alt_f4.to_bytes(), [0, 0x04, 0x3d, 0]);
}

#[test]
fn color_table_matches_readback() {
    let table = ColorTable::parse(&unhex(COLORS_HEX)).unwrap();
    let blue_at = [0usize, 9, 14, 15, 21, 77, 82, 83, 89];
    for i in 0..MATRIX_ENTRIES {
        let expected = if blue_at.contains(&i) {
            Rgb::new(0, 0, 0xff)
        } else {
            Rgb::new(0, 0, 0)
        };
        assert_eq!(table.get(i), Some(expected), "index {i}");
    }
    assert_eq!(table.get(MATRIX_ENTRIES), None);
}

#[test]
fn color_table_round_trips_and_edits() {
    let bytes = unhex(COLORS_HEX);
    let mut table = ColorTable::parse(&bytes).unwrap();
    assert_eq!(&table.encode()[..], &bytes[..]);
    assert!(table.set(35, Rgb::new(1, 2, 3)));
    assert!(!table.set(MATRIX_ENTRIES, Rgb::new(1, 2, 3)));
    assert_eq!(table.get(35), Some(Rgb::new(1, 2, 3)));
    assert_eq!(
        ColorTable::parse(&bytes[..10]),
        Err(ColorTableError::Length(10))
    );
}

#[test]
fn led_indices_match_layout() {
    assert_eq!(led_index(KeyId::Esc), Some(0));
    assert_eq!(led_index(KeyId::Space), Some(35));
    assert_eq!(led_index(KeyId::Fn), Some(LED_FN));
    assert_eq!(led_index(KeyId::RightArrow), Some(89));
    assert_eq!(key_for_led(53), Some(KeyId::Fn));
    assert_eq!(key_for_led(6), None);
    assert_eq!(key_for_led(75), None);
    assert_eq!(key_for_led(125), None);
    // Every physical key on the board has a distinct LED index.
    let mut seen = [false; MATRIX_ENTRIES];
    for key in F75_ANSI.keys {
        let idx = led_index(key.id).unwrap();
        assert!(!seen[idx], "duplicate LED index {idx}");
        seen[idx] = true;
        assert_eq!(key_for_led(idx), Some(key.id));
    }
    assert_eq!(seen.iter().filter(|b| **b).count(), 80);
}

#[test]
fn layer_sub_modes() {
    assert_eq!(Layer::Normal.sub(), 0);
    assert_eq!(Layer::Fn.sub(), 1);
    assert_eq!(Layer::from_sub(1), Some(Layer::Fn));
    assert_eq!(Layer::from_sub(2), None);
}
