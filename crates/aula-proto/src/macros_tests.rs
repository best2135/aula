#![allow(clippy::unwrap_used)]

use super::*;

fn unhex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn worked_macro() -> Macro {
    // §7 worked example app items: A tap, then B and C taps with
    // 50 ms before B and C (delay = before the item, §1.2).
    Macro::new(
        "a, b, c",
        Repeat::Times(1),
        vec![
            Action::KeyDown { usage: 0x04 },
            Action::KeyUp { usage: 0x04 },
            Action::Delay(50),
            Action::KeyDown { usage: 0x05 },
            Action::KeyUp { usage: 0x05 },
            Action::Delay(50),
            Action::KeyDown { usage: 0x06 },
            Action::KeyUp { usage: 0x06 },
        ],
    )
    .unwrap()
}

#[test]
fn worked_example_buffer_is_byte_exact() {
    // §7: directory addr 4 size 39, name_len 14, events
    // 00 00 00 04 / 80 00 00 04 / 00 00 32 05 / ... (§2 directory
    // and record rows; §2.2 event row).
    let buf = encode_macro_buffer(&[worked_macro()]).unwrap();
    assert_eq!(
        buf,
        unhex(
            "04 00 27 00 0e \
             61 00 2c 00 20 00 62 00 2c 00 20 00 63 00 \
             00 00 00 04 80 00 00 04 00 00 32 05 80 00 00 05 00 00 32 06 80 00 00 06"
        )
    );
    assert_eq!(buf.len(), 43);
}

#[test]
fn worked_example_upload_packets_are_byte_exact() {
    // §7 dongle write: cmd 0x03, block 0 = sub 0, 4 packets;
    // packet rows per §5.1 steps 1-2, packet framing per
    // docs/protocol/wireless.md packet table.
    let buf = encode_macro_buffer(&[worked_macro()]).unwrap();
    let packets = macro_upload_packets(&buf).unwrap();
    let got: Vec<Vec<u8>> = packets.iter().map(|p| p.bytes().to_vec()).collect();
    assert_eq!(
        got,
        vec![
            unhex("13 03 04 00 0e 04 00 27 00 0e 61 00 2c 00 20 00 62 00 2c 9c"),
            unhex("13 03 04 01 0e 00 20 00 63 00 00 00 00 04 80 00 00 04 00 34"),
            unhex("13 03 04 02 0e 00 32 05 80 00 00 05 00 00 32 06 80 00 00 9e"),
            unhex("13 03 04 03 01 06 00 00 00 00 00 00 00 00 00 00 00 00 00 24"),
        ]
    );
}

#[test]
fn read_request_matches_doc_bytes() {
    // §6 dongle read row and §7 read-back request: 13 43 01 00 00 … 57.
    assert_eq!(
        macro_read_request().bytes().as_slice(),
        &unhex("13 43 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 57")[..]
    );
}

#[test]
fn worked_example_matrix_entry_and_repeat_modes() {
    // §7 matrix entry for F12: 03 01 01 00 (§4 binding table:
    // [03, mode, count, index]; §3 hardware mode for Times(1)).
    assert_eq!(worked_macro().matrix_entry(0), [0x03, 0x01, 0x01, 0x00]);
    // §3 hardware mode/count rows.
    assert_eq!(Repeat::Times(3).hardware_mode_count(), (1, 3));
    assert_eq!(Repeat::UntilReleased.hardware_mode_count(), (2, 1));
    assert_eq!(Repeat::UntilAnyKeyPressed.hardware_mode_count(), (4, 1));
    assert_eq!(Repeat::Unset.hardware_mode_count(), (0, 1));
    assert_eq!(Repeat::Other(9).hardware_mode_count(), (9, 1));
    // §3 decode rows, round-tripped through from_hardware.
    for r in [
        Repeat::Times(1),
        Repeat::Times(255),
        Repeat::UntilReleased,
        Repeat::UntilAnyKeyPressed,
        Repeat::Unset,
        Repeat::Other(9),
    ] {
        let (mode, count) = r.hardware_mode_count();
        assert_eq!(Repeat::from_hardware(mode, count).unwrap(), r);
    }
}

#[test]
fn key_action_converts_the_matrix_entry() {
    use crate::keymap::KeyAction;
    // Times(1): hardware mode 1, count 1, at buffer index 0.
    assert_eq!(
        worked_macro().key_action(0),
        KeyAction::Macro {
            mode: 1,
            count: 1,
            buffer_id_minus_one: 0,
        }
    );
    // Repeat rows (§3) with a later buffer index.
    let tap = vec![Action::KeyDown { usage: 0x04 }];
    let m = Macro::new("x", Repeat::Times(3), tap.clone()).unwrap();
    assert_eq!(m.key_action(2).to_bytes(), m.matrix_entry(2));
    assert_eq!(m.key_action(2).to_bytes(), [0x03, 0x01, 3, 2]);
    for (repeat, mode, count) in [
        (Repeat::UntilReleased, 2, 1),
        (Repeat::UntilAnyKeyPressed, 4, 1),
        (Repeat::Unset, 0, 1),
    ] {
        let m = Macro::new("x", repeat, tap.clone()).unwrap();
        assert_eq!(
            m.key_action(5),
            KeyAction::Macro {
                mode,
                count,
                buffer_id_minus_one: 5,
            }
        );
    }
    // Upload and read use the named commands, not `Other` bytes.
    let packets = macro_upload_packets(&[0xabu8; 4]).unwrap();
    assert!(packets.iter().all(|p| p.command() == Command::SetMacro));
    assert_eq!(Command::SetMacro.byte(), MACRO_WRITE_CMD);
    assert_eq!(macro_read_request().command(), Command::GetMacro);
    assert_eq!(Command::GetMacro.byte(), MACRO_READ_CMD);
}

#[test]
fn event_kinds_encode_byte_exact() {
    // §2.3 kinds row (0 key, 1 modifier, 2 mouse button, 3 move X,
    // 4 move Y, 5 wheel) with §2.2 packing: byte0 =
    // (kind<<4)|(release<<7)|((delay>>16)&0xf), delay BE, code.
    // Modifier delay 0x12345 -> 11 23 45 e1 (§2.2 delay rows).
    let m = Macro::new(
        "kinds",
        Repeat::Times(1),
        vec![
            Action::Delay(0x12345),
            Action::ModifierDown { usage: 0xe1 },
            Action::ModifierUp { usage: 0xe1 },
            Action::MouseButtonDown {
                button: MouseButton::Left,
            },
            Action::MouseButtonUp {
                button: MouseButton::Left,
            },
            Action::MouseWheel { delta: 3 },
            Action::MouseWheel { delta: -2 },
            Action::MouseMoveX { delta: -1 },
            Action::MouseMoveY { delta: 5 },
        ],
    )
    .unwrap();
    let buf = encode_macro_buffer(std::slice::from_ref(&m)).unwrap();
    // Directory row (§2): one entry, addr 4, size 1+10+8*4 = 43.
    // Record name_len row (§2): 10 bytes, UTF-16LE "kinds".
    assert_eq!(
        buf,
        unhex(
            "04 00 2b 00 0a \
             6b 00 69 00 6e 00 64 00 73 00 \
             11 23 45 e1 90 00 00 e1 20 00 00 01 a0 00 00 01 \
             50 00 00 03 50 00 00 fe 30 00 00 ff 40 00 00 05"
        )
    );
    assert_eq!(parse_macro_buffer(&buf).unwrap(), vec![m]);
}

#[test]
fn mouse_button_codes_match_table() {
    // §2.4 mouse button row: 0xf0->1, 0xf1->2, 0xf2->4, 0xf3->8,
    // 0xf4->16 (unswapped, see MouseButton doc).
    assert_eq!(MouseButton::Left.code(), 1);
    assert_eq!(MouseButton::Right.code(), 2);
    assert_eq!(MouseButton::Middle.code(), 4);
    assert_eq!(MouseButton::Forward.code(), 8);
    assert_eq!(MouseButton::Back.code(), 16);
    assert_eq!(MouseButton::from_code(3), None);
}

#[test]
fn two_macro_directory_is_byte_exact() {
    // §2 directory row: N=2, first record at 8; each record here
    // is 1 + 2 (name) + 8 (two events) = 11 bytes.
    let a = Macro::new(
        "a",
        Repeat::Times(1),
        vec![
            Action::KeyDown { usage: 0x04 },
            Action::KeyUp { usage: 0x04 },
        ],
    )
    .unwrap();
    let b = Macro::new(
        "b",
        Repeat::Times(1),
        vec![
            Action::KeyDown { usage: 0x05 },
            Action::KeyUp { usage: 0x05 },
        ],
    )
    .unwrap();
    let buf = encode_macro_buffer(&[a.clone(), b.clone()]).unwrap();
    assert_eq!(
        buf,
        unhex(
            "08 00 0b 00 13 00 0b 00 \
             02 61 00 00 00 00 04 80 00 00 04 \
             02 62 00 00 00 00 05 80 00 00 05"
        )
    );
    assert_eq!(parse_macro_buffer(&buf).unwrap(), vec![a, b]);
}

#[test]
fn round_trip_preserves_unknown_events_and_padding() {
    // §2.2 kind field bits 6-4: kind 7 is not in the §2.3 table,
    // so the event stays raw (§2.2/§2.3 unknown -> Action::Unknown).
    let raw = [0x70, 0xde, 0xad, 0x01];
    let m = Macro::new(
        "raw",
        Repeat::Times(7),
        vec![
            Action::KeyDown { usage: 0x04 },
            Action::Unknown(raw),
            Action::KeyUp { usage: 0x04 },
        ],
    )
    .unwrap();
    let buf = encode_macro_buffer(std::slice::from_ref(&m)).unwrap();
    assert_eq!(&buf[buf.len() - 8..buf.len() - 4], &raw);
    let parsed = parse_macro_buffer(&buf).unwrap();
    // Repeat is not in the record (§1.3): parse fills Times(1).
    assert_eq!(parsed[0].repeat, Repeat::Times(1));
    assert_eq!(parsed[0].actions, m.actions);
    assert_eq!(parsed[0].name, m.name);
    // Repeat the buffer image byte-for-byte through parse/encode.
    assert_eq!(encode_macro_buffer(&parsed).unwrap(), buf);
    // Trailing zero-fill past the used length parses the same (§2).
    let mut padded = buf.clone();
    padded.resize(MACRO_BUFFER_SIZE, 0);
    assert_eq!(parse_macro_buffer(&padded).unwrap(), parsed);
}

#[test]
fn empty_set_and_empty_name() {
    // §4: with nothing bound the OEM sends no macro write; the
    // empty image is zero bytes here.
    assert_eq!(encode_macro_buffer(&[]).unwrap(), Vec::<u8>::new());
    assert_eq!(parse_macro_buffer(&[]).unwrap(), Vec::<Macro>::new());
    assert!(macro_upload_packets(&[]).unwrap().is_empty());
    // name_len 0 record row (§2): size 1, no name bytes, no events.
    let m = Macro::new("", Repeat::Unset, vec![]).unwrap();
    let buf = encode_macro_buffer(std::slice::from_ref(&m)).unwrap();
    assert_eq!(buf, unhex("04 00 01 00 00"));
    let parsed = parse_macro_buffer(&buf).unwrap();
    assert_eq!(parsed[0].name, "");
    assert!(parsed[0].actions.is_empty());
}

#[test]
fn construction_errors() {
    let tap = |usage| vec![Action::KeyDown { usage }, Action::KeyUp { usage }];
    // §1.1 name row: wchar[30]; 31 ASCII chars = 31 UTF-16 units.
    assert_eq!(
        Macro::new("a".repeat(31), Repeat::Times(1), tap(0x04)).err(),
        Some(MacroError::NameTooLong(31))
    );
    assert!(Macro::new("a".repeat(30), Repeat::Times(1), tap(0x04)).is_ok());
    // Non-BMP chars are 2 UTF-16 units (wchar[30], §1.1).
    assert_eq!(
        Macro::new("\u{1f600}".repeat(16), Repeat::Times(1), tap(0x04)).err(),
        Some(MacroError::NameTooLong(32))
    );
    // §3: Times(0) rejected; wide counts rejected past the byte.
    assert_eq!(
        Macro::new("x", Repeat::Times(0), tap(0x04)).err(),
        Some(MacroError::ZeroLoopCount)
    );
    assert_eq!(Repeat::times(0), Err(MacroError::ZeroLoopCount));
    assert_eq!(Repeat::times(256), Err(MacroError::LoopCountTooLarge(256)));
    assert_eq!(Repeat::times(255), Ok(Repeat::Times(255)));
    assert_eq!(Repeat::from_hardware(1, 0), Err(MacroError::ZeroLoopCount));
    // §2.2 delay rows: 20-bit field, max 0xFFFFF.
    assert_eq!(
        Macro::new(
            "x",
            Repeat::Times(1),
            vec![Action::Delay(0x100000), Action::KeyDown { usage: 0x04 }]
        )
        .err(),
        Some(MacroError::DelayTooLarge(0x100000))
    );
    assert!(
        Macro::new(
            "x",
            Repeat::Times(1),
            vec![Action::Delay(0xFFFFF), Action::KeyDown { usage: 0x04 }]
        )
        .is_ok()
    );
    assert_eq!(
        Macro::new(
            "x",
            Repeat::Times(1),
            vec![Action::Delay(0), Action::KeyDown { usage: 0x04 }]
        )
        .err(),
        Some(MacroError::ZeroDelay)
    );
    assert_eq!(
        Macro::new(
            "x",
            Repeat::Times(1),
            vec![
                Action::Delay(1),
                Action::Delay(2),
                Action::KeyDown { usage: 0x04 }
            ]
        )
        .err(),
        Some(MacroError::ConsecutiveDelays)
    );
    assert_eq!(
        Macro::new(
            "x",
            Repeat::Times(1),
            vec![Action::KeyDown { usage: 0x04 }, Action::Delay(1)]
        )
        .err(),
        Some(MacroError::TrailingDelay)
    );
    assert_eq!(
        Macro::new(
            "x",
            Repeat::Times(1),
            vec![Action::Delay(1), Action::Unknown([0x70, 0, 0, 1])]
        )
        .err(),
        Some(MacroError::DelayBeforeUnknown)
    );
    // §1.2: code 0 terminates the item list, so usage 0 is no key.
    assert_eq!(
        Macro::new("x", Repeat::Times(1), tap(0)).err(),
        Some(MacroError::ZeroKeyUsage)
    );
    // §2.3 kind rows: modifiers are kind 1, not kind 0.
    assert_eq!(
        Macro::new("x", Repeat::Times(1), tap(0xe0)).err(),
        Some(MacroError::ModifierUsageAsKey(0xe0))
    );
    assert_eq!(
        Macro::new(
            "x",
            Repeat::Times(1),
            vec![Action::ModifierDown { usage: 0x04 }]
        )
        .err(),
        Some(MacroError::InvalidModifierUsage(0x04))
    );
    // §2.4 wheel row: a zero parameter event is skipped by the OEM.
    assert_eq!(
        Macro::new("x", Repeat::Times(1), vec![Action::MouseWheel { delta: 0 }]).err(),
        Some(MacroError::ZeroWheelDelta)
    );
}

#[test]
fn encode_validates_macros_built_by_fields() {
    // Public fields bypass Macro::new; encode must still check.
    let mut m = worked_macro();
    m.actions.push(Action::Delay(1));
    assert_eq!(encode_macro_buffer(&[m]), Err(MacroError::TrailingDelay));
}

#[test]
fn set_level_limits() {
    // §2: directory holds 100 macros.
    let tiny = Macro::new("a", Repeat::Times(1), vec![]).unwrap();
    let many = vec![tiny.clone(); MAX_MACROS + 1];
    assert_eq!(
        encode_macro_buffer(&many),
        Err(MacroError::TooManyMacros(101))
    );
    assert!(encode_macro_buffer(&vec![tiny; MAX_MACROS]).is_ok());
    // §2.1 budget 4096: a max-name macro with enough events.
    let mut actions = Vec::new();
    for _ in 0..510 {
        actions.push(Action::KeyDown { usage: 0x04 });
        actions.push(Action::KeyUp { usage: 0x04 });
    }
    let big = Macro::new("a".repeat(30), Repeat::Times(1), actions).unwrap();
    // Record: 1 + 60 + 1020*4 = 4141 bytes, plus 4 directory bytes.
    assert_eq!(
        encode_macro_buffer(&[big]),
        Err(MacroError::BufferTooLarge(4145))
    );
    // Upload framing enforces the same budget on raw buffers.
    assert_eq!(
        macro_upload_packets(&vec![0u8; MACRO_BUFFER_SIZE + 1]),
        Err(MacroError::BufferTooLarge(MACRO_BUFFER_SIZE + 1))
    );
}

#[test]
fn upload_packets_split_into_blocks() {
    // §5.1 steps 1-2: 512-byte blocks, sub = block index, byte 2 =
    // packets in this block, byte 4 = (block<<4)|chunk_len.
    let buf = vec![0xabu8; 600];
    let packets = macro_upload_packets(&buf).unwrap();
    assert_eq!(packets.len(), 37 + 7);
    assert_eq!(packets[0].total(), 37);
    assert_eq!(packets[0].byte4(), 0x0e);
    assert_eq!(packets[36].byte4() & 0x0f, 8); // 512 = 36*14 + 8
    let b1 = &packets[37];
    assert_eq!(b1.total(), 7);
    assert_eq!(b1.index(), 0);
    assert_eq!(b1.byte4(), 0x1e); // sub 1, full chunk
    assert_eq!(packets[43].index(), 6);
    assert_eq!(packets[43].byte4() & 0x0f, 4); // 88 = 6*14 + 4
    assert_eq!(packets[43].byte4() >> 4, 1);
    // §5.1 step 4: a full 4096-byte buffer is 8 blocks of 37.
    let full = macro_upload_packets(&vec![0u8; MACRO_BUFFER_SIZE]).unwrap();
    assert_eq!(full.len(), 8 * 37);
    assert_eq!(full[8 * 37 - 1].byte4() >> 4, 7);
}

#[test]
fn parse_errors() {
    // Directory truncated: first address claims N=1 (4 bytes).
    assert_eq!(
        parse_macro_buffer(&[4, 0]),
        Err(MacroParseError::Truncated {
            needed: 4,
            found: 2
        })
    );
    // First address not a multiple of 4: no whole directory fits (§2).
    assert!(matches!(
        parse_macro_buffer(&unhex("06 00 01 00 00")),
        Err(MacroParseError::BadDirectory { index: 0, .. })
    ));
    // Record size runs past the buffer.
    assert!(matches!(
        parse_macro_buffer(&unhex("04 00 27 00 0e 61 00")),
        Err(MacroParseError::Truncated { .. })
    ));
    // Odd name_len: not UTF-16LE (§2 record row).
    assert_eq!(
        parse_macro_buffer(&unhex("04 00 02 00 01 61")),
        Err(MacroParseError::InvalidName { index: 0 })
    );
    // Unpaired surrogate in the name (§2 record row).
    assert_eq!(
        parse_macro_buffer(&unhex("04 00 03 00 02 00 d8")),
        Err(MacroParseError::InvalidName { index: 0 })
    );
    // Events not a multiple of 4 bytes (§2.2 event row).
    assert_eq!(
        parse_macro_buffer(&unhex("04 00 05 00 02 61 00 00 00")),
        Err(MacroParseError::BadRecordSize {
            index: 0,
            size: 5,
            name_len: 2
        })
    );
    // name_len beyond the record (§2 record row).
    assert!(matches!(
        parse_macro_buffer(&unhex("04 00 03 00 0a 61 00")),
        Err(MacroParseError::BadRecordSize { index: 0, .. })
    ));
    // name_len over the 60-byte cap (§2 record row, max 60).
    let mut buf = vec![4, 0, 63, 0, 62];
    buf.extend_from_slice(&[0x61, 0]);
    buf.resize(4 + 63, 0);
    assert_eq!(
        parse_macro_buffer(&buf),
        Err(MacroParseError::NameTooLong {
            index: 0,
            bytes: 62
        })
    );
    // Second entry address not contiguous after the first (§2).
    assert!(matches!(
        parse_macro_buffer(&unhex("08 00 01 00 0a 00 01 00 00 00")),
        Err(MacroParseError::BadDirectory { index: 1, .. })
    ));
}

#[test]
fn parse_empty_all_zero_store() {
    // Confirmed empty F75 macro store: 4,096 zero bytes
    // (`research/f75-wired-readback.md`).
    assert_eq!(
        parse_macro_buffer(&[0u8; MACRO_BUFFER_SIZE]).unwrap(),
        Vec::<Macro>::new()
    );
    assert_eq!(parse_macro_buffer(&[0u8; 4]).unwrap(), Vec::<Macro>::new());
    // Short all-zero input is truncated before the empty check.
    assert_eq!(
        parse_macro_buffer(&[0, 0]),
        Err(MacroParseError::Truncated {
            needed: 4,
            found: 2
        })
    );
    // Address 0 with a non-zero size is not the empty store.
    assert_eq!(
        parse_macro_buffer(&[0, 0, 1, 0]),
        Err(MacroParseError::BadDirectory {
            index: 0,
            addr: 0,
            size: 1
        })
    );
}

#[test]
fn parse_accepts_unpaired_press_as_stored() {
    // §1.2 pairing is an app-side validator rule (InitByMacro);
    // the buffer layer keeps what the device holds. One bare
    // KeyDown event 00 00 00 04 in a 1-char record.
    let parsed = parse_macro_buffer(&unhex("04 00 07 00 02 61 00 00 00 00 04")).unwrap();
    assert_eq!(parsed[0].actions, vec![Action::KeyDown { usage: 0x04 }]);
}
