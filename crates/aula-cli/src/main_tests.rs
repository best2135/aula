#![allow(clippy::unwrap_used)]

use super::*;

// Real F75 readback (research/f75-readback.md).
const LED_HEX: &str = concat!(
    "000303020000040407000f200100010000000100020100ff0200010001000301",
    "000000000000000000000000000000000000000000000000ffff093504370537",
    "0837093700370837093709370937083506370937093702370237043709370937",
    "0937074707470744074407440744074407440744040904040404040404045aa5"
);

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn format_settings_prints_named_fields() {
    let mut block = LedBlock::parse(&unhex(LED_HEX)).unwrap();
    let text = format_settings(&block);
    assert!(text.contains("mode: Windmill (15)\n"), "{text}");
    assert!(text.contains("custom: false (raw 0)\n"), "{text}");
    assert!(text.contains("sleep: 60s (raw 2)\n"), "{text}");
    assert!(text.contains("debounce: stage 3 (raw 2)\n"), "{text}");
    assert!(text.contains("start_gp (0x0b): 32 (0x20)\n"), "{text}");
    assert!(text.contains("combo_value (0x16): 0\n"), "{text}");
    assert!(
        text.contains("  14 Windmill: brightness=2 speed=3 color=7\n"),
        "{text}"
    );
    assert!(
        text.contains("  0 Static: brightness=9 speed=3 color=5\n"),
        "{text}"
    );

    block.set_sleep(SleepTimer::Off);
    let text = format_settings(&block);
    assert!(text.contains("sleep: off (raw 0)\n"), "{text}");
}
