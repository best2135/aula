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
    // The knob/wheel position: a factory type-0x07 code with no OEM name.
    assert_eq!(km.get(84), Some(&KeyAction::system(0x1d)));
    assert_eq!(
        km.get(84).map(|a| a.display_name()),
        Some("System function 0x1d".to_string())
    );
    assert_eq!(km.get(126), None);
}

#[test]
fn fn_layer_matches_readback() {
    let km = Keymap::parse(&unhex(MATRIX1_HEX)).unwrap();
    assert_eq!(km.get(0), Some(&KeyAction::system(0x04))); // Reset preset
    assert_eq!(km.get(12), Some(&KeyAction::Media(0x0223))); // F1: browser home
    // Fn+W switches the keyboard to Windows mode (system code 0x18).
    assert_eq!(km.get(14), Some(&KeyAction::system(0x18)));
    assert_eq!(
        km.get(14).map(|a| a.display_name()),
        Some("Windows mode".to_string())
    );
    assert_eq!(
        km.get(36),
        Some(&KeyAction::lighting(0x03, 0x02, 0x00)) // F5: brightness down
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
fn typed_entries_parse_and_round_trip() {
    let cases: [([u8; 4], KeyAction); 18] = [
        ([0, 0, 0, 0x29], KeyAction::keyboard(0x29)),
        ([0, 0x02, 0, 0], KeyAction::modifier_only(0x02)),
        (
            [0, 0x04, 0x3d, 0],
            KeyAction::Keyboard {
                modifiers: 0x04,
                first: 0x3d,
                second: 0,
            },
        ),
        (
            [0x01, 0x01, 0x01, 0x00],
            KeyAction::Mouse(MouseAction::LeftClick),
        ),
        (
            [0x01, 0x08, 0x00, 0x00],
            KeyAction::Mouse(MouseAction::ScrollUp),
        ),
        (
            [0x01, 0x09, 0x00, 0x00],
            KeyAction::Mouse(MouseAction::ScrollDown),
        ),
        // Unresolved mouse minor: typed as Raw, bytes preserved.
        (
            [0x01, 0x01, 0x03, 0x32],
            KeyAction::Mouse(MouseAction::Raw([0x01, 0x01, 0x03, 0x32])),
        ),
        ([0x02, 0x00, 0x02, 0x21], KeyAction::Media(0x0221)),
        (
            [0x03, 0x02, 0x04, 0x07],
            KeyAction::Macro {
                mode: 2,
                count: 4,
                buffer_id_minus_one: 7,
            },
        ),
        ([0x07, 0x00, 0x00, 0x18], KeyAction::System(0x18)),
        ([0x07, 0x00, 0x00, 0x05], KeyAction::System(0x05)),
        (
            [0x08, 0x03, 0x01, 0x00],
            KeyAction::Lighting {
                group: 3,
                sub: 1,
                code: 0,
            },
        ),
        (
            [0x08, 0x02, 0x00, 0x00],
            KeyAction::Lighting {
                group: 2,
                sub: 0,
                code: 0,
            },
        ),
        ([0x0d, 0x00, 0x00, 0x00], KeyAction::Fn),
        ([0x0d, 0x01, 0x00, 0x00], KeyAction::Fn2),
        // Bytes that fit no typed form stay verbatim.
        (
            [0x02, 0x01, 0x12, 0x34],
            KeyAction::Unknown([0x02, 0x01, 0x12, 0x34]),
        ),
        (
            [0x07, 0x01, 0x00, 0x01],
            KeyAction::Unknown([0x07, 0x01, 0x00, 0x01]),
        ),
        (
            [0x05, 0x00, 0x00, 0x07],
            KeyAction::Unknown([0x05, 0x00, 0x00, 0x07]),
        ),
    ];
    for (bytes, expected) in cases {
        assert_eq!(KeyAction::from_bytes(bytes), expected, "{bytes:02x?}");
        assert_eq!(expected.to_bytes(), bytes, "{bytes:02x?}");
        assert_eq!(KeyAction::from_bytes(expected.to_bytes()), expected);
    }
    assert!(KeyAction::Fn2.is_fn());
    assert!(!KeyAction::keyboard(0x29).is_fn());
}

#[test]
fn display_names_cover_every_variant() {
    assert_eq!(KeyAction::Disabled.display_name(), "Disabled");
    assert_eq!(KeyAction::keyboard(0x29).display_name(), "Esc");
    assert_eq!(KeyAction::keyboard(0x2c).display_name(), "Space");
    assert_eq!(KeyAction::modifier_only(0x02).display_name(), "Shift");
    assert_eq!(
        KeyAction::keyboard_with_modifiers(0x01, 0x1d).display_name(),
        "Ctrl+Z"
    );
    assert_eq!(
        KeyAction::from_bytes([0, 0x04, 0x3d, 0]).display_name(),
        "Close window (Alt+F4)"
    );
    assert_eq!(
        KeyAction::Mouse(MouseAction::LeftClick).display_name(),
        "Left click"
    );
    assert_eq!(
        KeyAction::Mouse(MouseAction::ScrollDown).display_name(),
        "Scroll down"
    );
    assert_eq!(
        KeyAction::Mouse(MouseAction::Raw([1, 1, 3, 0x32])).display_name(),
        "Mouse 01 01 03 32"
    );
    assert_eq!(KeyAction::Media(0x00cd).display_name(), "Play/Pause");
    assert_eq!(KeyAction::Media(0x0999).display_name(), "Media usage 0x999");
    assert_eq!(
        KeyAction::macro_entry(2, 4, 7).display_name(),
        "Macro 8 (mode 2, count 4)"
    );
    assert_eq!(KeyAction::System(0x01).display_name(), "Lock Win key");
    assert_eq!(KeyAction::System(0x18).display_name(), "Windows mode");
    assert_eq!(
        KeyAction::System(0x1d).display_name(),
        "System function 0x1d"
    );
    assert_eq!(
        KeyAction::lighting(3, 1, 0).display_name(),
        "LED brightness up"
    );
    assert_eq!(
        KeyAction::lighting(2, 0, 0).display_name(),
        "Lighting function group 2, sub 0, code 0"
    );
    assert_eq!(KeyAction::Fn.display_name(), "Fn");
    assert_eq!(KeyAction::Fn2.display_name(), "Fn2");
    assert_eq!(
        KeyAction::Unknown([5, 0, 0, 7]).display_name(),
        "Unknown 05 00 00 07"
    );
}

#[test]
fn assignable_actions_cover_the_oem_preset_table() {
    use crate::{HID_USAGES, MODIFIERS};
    let count = |category: ActionCategory| {
        ASSIGNABLE_ACTIONS
            .iter()
            .filter(|a| a.category == category)
            .count()
    };
    assert_eq!(
        count(ActionCategory::Keyboard),
        HID_USAGES.len() + MODIFIERS.len()
    );
    assert_eq!(count(ActionCategory::Mouse), 5);
    assert_eq!(count(ActionCategory::Media), 14);
    // 9 command combos plus Disable.
    assert_eq!(count(ActionCategory::Command), 10);
    assert_eq!(count(ActionCategory::System), 3);
    // No duplicate actions, and every name is filled in.
    let mut seen: Vec<[u8; 4]> = ASSIGNABLE_ACTIONS
        .iter()
        .map(|a| a.action.to_bytes())
        .collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), ASSIGNABLE_ACTIONS.len());
    assert!(ASSIGNABLE_ACTIONS.iter().all(|a| !a.name.is_empty()));
    let has = |action: KeyAction| ASSIGNABLE_ACTIONS.iter().any(|a| a.action == action);
    assert!(has(KeyAction::keyboard(0x29))); // Esc as a plain key
    assert!(has(KeyAction::modifier_only(0x02))); // Shift alone
    assert!(has(KeyAction::from_bytes([0, 0x04, 0x3d, 0]))); // Alt+F4 preset
    assert!(has(KeyAction::Disabled));
    assert!(has(KeyAction::Mouse(MouseAction::LeftClick)));
    assert!(has(KeyAction::Media(0x0223))); // browser home is offered
    assert!(has(KeyAction::System(0x01)));
    // Converted by the OEM but not offered in its dialog: neither
    // mouse scroll/double-click, unlisted media, Windows mode, nor
    // any lighting function is assignable from the preset table.
    assert!(!has(KeyAction::Mouse(MouseAction::ScrollUp)));
    assert!(!has(KeyAction::Mouse(MouseAction::DoubleClick)));
    assert!(!has(KeyAction::Media(0x0183)));
    assert!(!has(KeyAction::Media(0x0221)));
    assert!(!has(KeyAction::System(0x18)));
    assert!(!has(KeyAction::lighting(3, 1, 0)));
}

#[test]
fn set_packets_frame_the_whole_layer() {
    use crate::Packet;
    let bytes = unhex(MATRIX1_HEX);
    let km = Keymap::parse(&bytes).unwrap();
    let packets = km.set_packets(Layer::Fn);
    assert_eq!(packets.len(), 36);
    let mut reassembled = Vec::new();
    for (i, packet) in packets.iter().enumerate() {
        // Framing checksums hold for every packet.
        assert_eq!(Packet::parse(packet.bytes()).unwrap(), *packet);
        assert_eq!(packet.command(), Command::SetMatrix);
        assert_eq!(packet.total(), 36);
        assert_eq!(packet.index() as usize, i);
        assert_eq!(packet.byte4() >> 4, Layer::Fn.sub());
        let len = (packet.byte4() & 0x0f) as usize;
        reassembled.extend_from_slice(&packet.payload()[..len]);
    }
    assert_eq!(reassembled, bytes);
    // The normal layer uses sub-mode 0.
    let normal = Keymap::parse(&unhex(MATRIX0_HEX)).unwrap();
    assert_eq!(normal.set_packets(Layer::Normal)[0].byte4() >> 4, 0);
    // The get request for a layer is one request packet, sub-mode set,
    // no payload.
    let req = Keymap::get_request(Layer::Fn);
    assert_eq!(req.command(), Command::GetMatrix);
    assert_eq!(req.total(), 1);
    assert_eq!(req.index(), 0);
    assert_eq!(req.byte4(), 0x10);
    assert_eq!(Keymap::get_request(Layer::Normal).byte4(), 0x00);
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

#[test]
fn color_table_all_off() {
    let table = ColorTable::all_off();
    assert!(table.colors.iter().all(|c| *c == Rgb::default()));
    assert_eq!(table.encode(), [0u8; COLOR_TABLE_LEN]);
    assert_eq!(table.get(0), Some(Rgb::default()));
}

#[test]
fn color_table_get_request_and_set_packets() {
    use crate::Packet;
    for group in [0u8, 1, 2] {
        let req = ColorTable::get_request(group);
        assert_eq!(req.command(), Command::GetColors);
        assert_eq!(req.command().byte(), 0x42);
        assert_eq!(req.total(), 1);
        assert_eq!(req.index(), 0);
        assert_eq!(req.byte4(), group << 4);
    }
    let bytes = unhex(COLORS_HEX);
    let table = ColorTable::parse(&bytes).unwrap();
    // 378 bytes at 14 bytes per packet, sub-mode = group.
    for group in [0u8, 1] {
        let packets = table.set_packets(group);
        assert_eq!(packets.len(), 27);
        let mut reassembled = Vec::new();
        for (i, packet) in packets.iter().enumerate() {
            assert_eq!(Packet::parse(packet.bytes()).unwrap(), *packet);
            assert_eq!(packet.command(), Command::SetColors);
            assert_eq!(packet.total(), 27);
            assert_eq!(packet.index() as usize, i);
            assert_eq!(packet.byte4(), (group << 4) | 14);
            reassembled.extend_from_slice(packet.payload());
        }
        assert_eq!(reassembled, bytes);
    }
    // All-off writes an all-zero 378-byte table.
    let off_packets = ColorTable::all_off().set_packets(0);
    assert_eq!(off_packets.len(), 27);
    assert!(
        off_packets
            .iter()
            .all(|p| p.payload().iter().all(|b| *b == 0))
    );
}
