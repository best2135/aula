#![allow(clippy::unwrap_used)]

use super::*;
use crate::Command;
use crate::Packet;
use crate::write_packets;

// Real F75 readback (research/f75-readback.md).
const LED_HEX: &str = concat!(
    "000303020000040407000f200100010000000100020100ff0200010001000301",
    "000000000000000000000000000000000000000000000000ffff093504370537",
    "0837093700370837093709370937083506370937093702370237043709370937",
    "0937074707470744074407440744074407440744040904040404040404045aa5"
);

const RGB_HEX: &str = concat!(
    "ff000000ff000000ffffff00ff00ff00ffffffffffff000000ff000000ffffff",
    "00ff00ff00ffffffffffff000000ff000000ffffff00ff00ff00ffffffffffff",
    "000000ff000000ffffff00ff00ff00ffffffffffff000000ff000000ffffff00",
    "ff00ff00ffffffffffff000000ff000000ffffff00ff00ff00ffffffffffff00",
    "0000ff000000ffffff00ff00ff00ffffffffffff000000ff000000ffffff00ff",
    "00ff00ffffffffffff000000ff000000ffffff00ff00ff00ffffffffffff0000",
    "00ff000000ffffff00ff00ff00ffffffffffff000000ff000000ffffff00ff00",
    "ff00ffffffffffff000000ff000000ffffff00ff00ff00ffffffffffff000000",
    "ff000000ffffff00ff00ff00ffffffffffff000000ff000000ffffff00ff00ff",
    "00ffffffffffff000000ff000000ffffff00ff00ff00ffffffffffff000000ff",
    "000000ffffff00ff00ff00ffffffffffff000000ff000000ffffff00ff00ff00",
    "ffffffffffff000000ff000000ffffff00ff00ff00ffffffffffff000000ff00",
    "0000ffffff00ff00ff00ffffffffffff000000ff000000ffffff00ff00ff00ff",
    "ffffffffff000000ff000000ffffff00ff00ff00ffffffffffff000000ff0000",
    "00ffffff00ff00ff00ffffffffffff000000ff000000ffffff00ff00ff00ffff",
    "ffffff0300000000cd01"
);

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn led_block_parses_readback() {
    let block = LedBlock::parse(&unhex(LED_HEX)).unwrap();
    assert_eq!(block.mode, Effect::Windmill);
    assert_eq!(block.custom_flag, 0);
    assert_eq!(block.sleep, SleepTimer::Sec60);
    assert_eq!(block.sleep.raw(), 2);
    assert_eq!(block.sleep.seconds(), Some(60));
    assert_eq!(block.footer, LED_FOOTER);
    let slot = block.slot(Effect::Windmill).unwrap();
    assert_eq!(slot.brightness, 2);
    assert_eq!(slot.speed, 3);
    assert_eq!(slot.color_index, COLOR_INDEX_MULTICOLOR);
    let slot0 = block.slot(Effect::Static).unwrap();
    assert_eq!(
        (slot0.brightness, slot0.speed, slot0.color_index),
        (9, 3, 5)
    );
}

#[test]
fn led_block_round_trips() {
    let bytes = unhex(LED_HEX);
    let block = LedBlock::parse(&bytes).unwrap();
    assert_eq!(&block.encode()[..], &bytes[..]);
}

#[test]
fn led_block_rejects_bad_footer_and_length() {
    let mut bytes = unhex(LED_HEX);
    bytes[0x7f] = 0;
    assert_eq!(LedBlock::parse(&bytes), Err(LedError::Footer([0x5a, 0x00])));
    assert_eq!(LedBlock::parse(&bytes[..64]), Err(LedError::Length(64)));
}

#[test]
fn set_mode_sets_custom_flag() {
    let mut block = LedBlock::parse(&unhex(LED_HEX)).unwrap();
    block.set_mode(Effect::Custom);
    assert_eq!(block.custom_flag, 1);
    assert_eq!(block.encode()[OFF_CUSTOM], 1);
    assert_eq!(block.encode()[OFF_MODE], MODE_CUSTOM);
    block.set_mode(Effect::Static);
    assert_eq!(block.custom_flag, 0);
}

fn changed_offsets(before: &[u8; LED_BLOCK_LEN], after: &[u8; LED_BLOCK_LEN]) -> Vec<usize> {
    before
        .iter()
        .zip(after.iter())
        .enumerate()
        .filter(|(_, (b, a))| b != a)
        .map(|(i, _)| i)
        .collect()
}

#[test]
fn named_fields_match_readback() {
    let block = LedBlock::parse(&unhex(LED_HEX)).unwrap();
    assert_eq!(block.mode, Effect::Windmill);
    assert_eq!(block.mode.byte(), 15);
    assert_eq!(block.custom_flag, 0);
    assert!(!block.is_custom());
    assert_eq!(block.debounce_raw(), 2);
    assert_eq!(block.debounce_stage(), 3);
    assert_eq!(block.start_gp(), 0x20);
    assert_eq!(block.combo_value(), 0x00);
    assert_eq!(block.slot_separator(), SLOT_SEPARATOR);
    assert_eq!(&block.encode()[0x38..0x3a], &[0xff, 0xff]);
    // Per-mode slot fields (slot 14 is the active Windmill effect).
    assert_eq!(block.slot_brightness(Effect::Windmill), Some(2));
    assert_eq!(block.slot_speed(Effect::Windmill), Some(3));
    assert_eq!(block.slot_color_index(Effect::Windmill), Some(7));
    assert_eq!(block.slot_brightness(Effect::Static), Some(9));
    assert_eq!(block.slot_speed(Effect::Static), Some(3));
    assert_eq!(block.slot_color_index(Effect::Static), Some(5));
    assert_eq!(block.slot_brightness(Effect::NeonStream), Some(8));
    assert_eq!(block.slot_color_index(Effect::NeonStream), Some(5));
    assert_eq!(block.slot_brightness(Effect::RainbowWheel), Some(0));
    assert_eq!(block.slot_brightness(Effect::Custom), Some(9));
    assert_eq!(block.slot_brightness(Effect::Off), None);
    assert_eq!(block.slot_speed(Effect::Other(99)), None);
    assert_eq!(Effect::for_slot(14), Some(Effect::Windmill));
    assert_eq!(Effect::for_slot(19), None);
    for i in 0..EFFECT_SLOTS {
        assert_eq!(Effect::for_slot(i).unwrap().slot(), Some(i));
    }
}

#[test]
fn setters_change_only_their_bytes() {
    let mut block = LedBlock::parse(&unhex(LED_HEX)).unwrap();

    // Mode + custom flag.
    let before = block.encode();
    block.set_mode(Effect::Custom);
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![OFF_CUSTOM, OFF_MODE]);
    assert_eq!(after[OFF_CUSTOM], 1);
    assert_eq!(after[OFF_MODE], MODE_CUSTOM);

    let before = after;
    block.set_custom_flag(false);
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![OFF_CUSTOM]);

    let before = after;
    block.set_mode(Effect::Windmill);
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![OFF_MODE]);

    // Sleep timer: enum, seconds, off, and a rejected value.
    let before = after;
    block.set_sleep(SleepTimer::Sec300);
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![OFF_SLEEP]);
    assert_eq!(after[OFF_SLEEP], 10);

    let before = after;
    assert!(block.set_sleep_seconds(120));
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![OFF_SLEEP]);
    assert_eq!(after[OFF_SLEEP], 4);

    let before = after;
    block.set_sleep(SleepTimer::Off);
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![OFF_SLEEP]);
    assert_eq!(after[OFF_SLEEP], 0);
    assert!(block.set_sleep_seconds(0));
    assert_eq!(block.encode(), after);

    let before = after;
    assert!(!block.set_sleep_seconds(61));
    assert_eq!(block.encode(), before);

    // Debounce: displayed stage stores byte stage-1.
    let before = after;
    assert!(block.set_debounce_stage(5));
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![OFF_DEBOUNCE]);
    assert_eq!(after[OFF_DEBOUNCE], 4);
    assert_eq!(block.debounce_stage(), 5);

    let before = after;
    assert!(!block.set_debounce_stage(0));
    assert!(!block.set_debounce_stage(257));
    assert_eq!(block.encode(), before);
    block.set_debounce_raw(2);
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![OFF_DEBOUNCE]);
    assert_eq!(block.debounce_stage(), 3);

    // Raw OEM bytes at 0x0b and 0x16.
    let before = after;
    block.set_start_gp(0x21);
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![OFF_START_GP]);

    let before = after;
    block.set_combo_value(3);
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![OFF_COMBO]);

    // Slot fields: Windmill is slot 14 at 0x56..0x58.
    let windmill_brightness = OFF_SLOTS + 2 * 14;
    let before = after;
    assert!(block.set_slot_brightness(Effect::Windmill, 5));
    let after = block.encode();
    assert_eq!(changed_offsets(&before, &after), vec![windmill_brightness]);
    assert_eq!(after[windmill_brightness], 5);

    let before = after;
    assert!(block.set_slot_speed(Effect::Windmill, 1));
    let after = block.encode();
    assert_eq!(
        changed_offsets(&before, &after),
        vec![windmill_brightness + 1]
    );
    assert_eq!(after[windmill_brightness + 1], 0x17);

    let before = after;
    assert!(block.set_slot_color_index(Effect::Windmill, 2));
    let after = block.encode();
    assert_eq!(
        changed_offsets(&before, &after),
        vec![windmill_brightness + 1]
    );
    assert_eq!(after[windmill_brightness + 1], 0x12);

    let before = after;
    assert!(block.set_slot(
        Effect::Static,
        EffectSlot {
            brightness: 1,
            speed: 0,
            color_index: 0,
        },
    ));
    let after = block.encode();
    assert_eq!(
        changed_offsets(&before, &after),
        vec![OFF_SLOTS, OFF_SLOTS + 1]
    );
    assert_eq!(&after[OFF_SLOTS..OFF_SLOTS + 2], &[1, 0x00]);

    // Out-of-range values and slotless effects change nothing.
    let before = after;
    assert!(!block.set_slot_brightness(Effect::Windmill, MAX_BRIGHTNESS + 1));
    assert!(!block.set_slot_speed(Effect::Windmill, MAX_SPEED + 1));
    assert!(!block.set_slot_color_index(Effect::Windmill, MAX_COLOR_INDEX + 1));
    assert!(!block.set_slot_brightness(Effect::Off, 1));
    assert!(!block.set_slot_speed(Effect::Other(99), 1));
    assert!(!block.set_slot_color_index(Effect::Off, 1));
    assert!(!block.set_slot(
        Effect::Off,
        EffectSlot {
            brightness: 1,
            speed: 1,
            color_index: 1,
        },
    ));
    assert_eq!(block.encode(), before);
}

#[test]
fn unnamed_sleep_raw_round_trips() {
    for raw in [0u8, 1, 2, 99] {
        let mut bytes = unhex(LED_HEX);
        bytes[OFF_SLEEP] = raw;
        let block = LedBlock::parse(&bytes).unwrap();
        assert_eq!(block.sleep.raw(), raw);
        assert_eq!(&block.encode()[..], &bytes[..]);
    }
    let mut bytes = unhex(LED_HEX);
    bytes[OFF_SLEEP] = 0;
    assert_eq!(LedBlock::parse(&bytes).unwrap().sleep, SleepTimer::Off);
}

#[test]
fn set_led_packet_sequence_matches_wireless_framing() {
    let mut block = LedBlock::parse(&unhex(LED_HEX)).unwrap();
    block.set_mode(Effect::Custom);
    block.set_sleep(SleepTimer::Sec300);
    let encoded = block.encode();
    // SET 0x04, sub 0: 128 bytes cut into ten 14-byte packets (last 2),
    // as in wireless.md "Writes"; checksums must re-parse.
    let packets = write_packets(Command::SetLed, 0, &encoded);
    assert_eq!(packets.len(), 10);
    let mut reassembled = Vec::new();
    for (i, packet) in packets.iter().enumerate() {
        assert_eq!(packet.command(), Command::SetLed);
        assert_eq!(packet.command().byte(), 0x04);
        assert_eq!(packet.total(), 10);
        assert_eq!(packet.index() as usize, i);
        let want_len = if i < 9 { 14 } else { 2 };
        assert_eq!(packet.byte4(), want_len as u8);
        assert_eq!(Packet::parse(packet.bytes()).unwrap(), *packet);
        reassembled.extend_from_slice(&packet.payload()[..want_len]);
    }
    assert_eq!(reassembled, encoded);
    assert_eq!(&reassembled[..14], &encoded[..14]);
    assert_eq!(&reassembled[126..], &[0x5a, 0xa5]);
}

#[test]
fn effect_slots_and_capabilities() {
    assert_eq!(Effect::Static.slot(), Some(0));
    assert_eq!(Effect::Windmill.slot(), Some(14));
    assert_eq!(Effect::Custom.slot(), Some(18));
    assert_eq!(Effect::Off.slot(), None);
    assert_eq!(Effect::Other(99).slot(), None);
    assert!(!Effect::Static.supports_speed());
    assert!(Effect::Breathing.supports_speed());
    assert!(Effect::Breathing.supports_color());
    assert!(!Effect::Rainbow.supports_color());
    assert!(Effect::Custom.is_custom());
    assert_eq!(Effect::from_byte(15), Effect::Windmill);
    assert_eq!(Effect::Other(42).byte(), 42);
}

#[test]
fn sleep_table_round_trips() {
    for (secs, raw) in SLEEP_TABLE {
        let timer = SleepTimer::from_raw(raw);
        assert_eq!(SleepTimer::from_seconds(secs), Some(timer));
        assert_eq!(timer.seconds(), Some(secs));
        assert_eq!(timer.raw(), raw);
        assert!(!timer.is_off());
    }
    assert_eq!(SleepTimer::from_seconds(61), None);
    assert_eq!(SleepTimer::from_seconds(0), Some(SleepTimer::Off));
    assert_eq!(SleepTimer::Off.seconds(), None);
    assert_eq!(SleepTimer::Off.raw(), 0);
    assert!(SleepTimer::Off.is_off());
    assert_eq!(SleepTimer::default(), SleepTimer::Off);
    // Raw 1 (30 s, parser-default rows only) is preserved unnamed.
    assert_eq!(SleepTimer::from_raw(1), SleepTimer::Other(1));
    assert_eq!(SleepTimer::Other(1).raw(), 1);
    assert_eq!(SleepTimer::Other(1).seconds(), None);
}

#[test]
fn effect_slot_bytes() {
    let slot = EffectSlot::from_bytes([9, 0x35]);
    assert_eq!((slot.brightness, slot.speed, slot.color_index), (9, 3, 5));
    assert_eq!(slot.to_bytes(), [9, 0x35]);
}

#[test]
fn rgb_table_parses_readback() {
    let table = RgbTable::parse(&unhex(RGB_HEX)).unwrap();
    assert_eq!(table.trailer, [0x03, 0x00, 0x00, 0x00, 0x00, 0xcd, 0x01]);
    // Every palette in this readback holds the factory rainbow.
    let expected = [
        Rgb::new(0xff, 0, 0),
        Rgb::new(0, 0xff, 0),
        Rgb::new(0, 0, 0xff),
        Rgb::new(0xff, 0xff, 0),
        Rgb::new(0xff, 0, 0xff),
        Rgb::new(0, 0xff, 0xff),
        Rgb::new(0xff, 0xff, 0xff),
    ];
    assert_eq!(table.palettes[0], expected);
    assert_eq!(table.palettes[22], expected);
    assert_eq!(table.palette_for_effect(Effect::Windmill), Some(&expected));
    assert_eq!(table.palette_for_slot(0), Some(&expected));
}

#[test]
fn rgb_table_round_trips() {
    let bytes = unhex(RGB_HEX);
    let table = RgbTable::parse(&bytes).unwrap();
    assert_eq!(&table.encode()[..], &bytes[..]);
    assert_eq!(
        RgbTable::parse(&bytes[..100]),
        Err(RgbTableError::Length(100))
    );
}

#[test]
fn led_block_get_request_and_set_packets() {
    let req = LedBlock::get_request();
    assert_eq!(req.command(), Command::GetLed);
    assert_eq!(req.command().byte(), 0x44);
    assert_eq!(req.total(), 1);
    assert_eq!(req.index(), 0);
    assert_eq!(req.byte4(), 0);
    let block = LedBlock::parse(&unhex(LED_HEX)).unwrap();
    let packets = block.set_packets();
    assert_eq!(packets.len(), 10);
    let mut reassembled = Vec::new();
    for (i, packet) in packets.iter().enumerate() {
        assert_eq!(Packet::parse(packet.bytes()).unwrap(), *packet);
        assert_eq!(packet.command(), Command::SetLed);
        assert_eq!(packet.total(), 10);
        assert_eq!(packet.index() as usize, i);
        assert_eq!(packet.byte4() >> 4, 0);
        let want_len = if i < 9 { 14 } else { 2 };
        assert_eq!(packet.byte4() & 0x0f, want_len as u8);
        reassembled.extend_from_slice(&packet.payload()[..want_len]);
    }
    assert_eq!(reassembled, block.encode());
}

#[test]
fn rgb_table_get_request_and_set_packets() {
    let req = RgbTable::get_request();
    assert_eq!(req.command(), Command::GetRgbTable);
    assert_eq!(req.command().byte(), 0x49);
    assert_eq!(req.total(), 1);
    assert_eq!(req.index(), 0);
    assert_eq!(req.byte4(), 0);
    let bytes = unhex(RGB_HEX);
    let table = RgbTable::parse(&bytes).unwrap();
    let packets = table.set_packets();
    // 490 bytes at 14 bytes per packet.
    assert_eq!(packets.len(), 35);
    let mut reassembled = Vec::new();
    for (i, packet) in packets.iter().enumerate() {
        assert_eq!(Packet::parse(packet.bytes()).unwrap(), *packet);
        assert_eq!(packet.command(), Command::SetRgbTable);
        assert_eq!(packet.total(), 35);
        assert_eq!(packet.index() as usize, i);
        assert_eq!(packet.byte4(), 14);
        reassembled.extend_from_slice(packet.payload());
    }
    assert_eq!(reassembled, bytes);
}
