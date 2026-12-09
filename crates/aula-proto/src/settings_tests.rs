#![allow(clippy::unwrap_used)]

use super::*;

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
    assert_eq!(block.sleep, SleepTimer(2));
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
        assert_eq!(SleepTimer::from_seconds(secs), Some(SleepTimer(raw)));
        assert_eq!(SleepTimer(raw).seconds(), Some(secs));
    }
    assert_eq!(SleepTimer::from_seconds(61), None);
    assert_eq!(SleepTimer(0).seconds(), None);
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
