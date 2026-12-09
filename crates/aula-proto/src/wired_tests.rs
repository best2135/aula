#![allow(clippy::unwrap_used)]

use super::*;

fn reply(model: u8) -> Vec<u8> {
    let mut b = vec![0u8; REPORT_LEN];
    b[0] = REPORT_ID;
    b[13] = model;
    b
}

#[test]
fn detect_request_matches_source_bytes() {
    let r = detect_request();
    assert_eq!(r.bytes().len(), 520);
    assert_eq!(&r.bytes()[..7], &[0x06, 0x82, 0x01, 0x00, 0x01, 0x00, 0x06]);
    assert!(r.bytes()[7..].iter().all(|&b| b == 0));
}

#[test]
fn parse_model_reads_f75_and_f99() {
    assert_eq!(parse_model(&reply(0xCD)), Some(Model::F75));
    assert_eq!(parse_model(&reply(0xA4)), Some(Model::F99));
    assert_eq!(parse_model(&reply(0x42)), Some(Model::Unknown(0x42)));
}

#[test]
fn parse_model_rejects_short_and_foreign_replies() {
    assert_eq!(parse_model(&[]), None);
    assert_eq!(parse_model(&[0x06; 13]), None);
    let mut foreign = reply(0xCD);
    foreign[0] = 0x13;
    assert_eq!(parse_model(&foreign), None);
}

#[test]
fn direct_frame_header_matches_source_bytes() {
    let f = direct_frame(&[]);
    assert_eq!(
        &f.bytes()[..8],
        &[0x06, 0x08, 0x00, 0x00, 0x01, 0x00, 0x7A, 0x01]
    );
    assert!(f.bytes()[8..].iter().all(|&b| b == 0));
}

#[test]
fn direct_frame_places_triplets_in_led_index_order() {
    let colors = [
        Rgb::new(0x11, 0x22, 0x33),
        Rgb::new(0x44, 0x55, 0x66),
        Rgb::new(0x77, 0x88, 0x99),
    ];
    let f = direct_frame(&colors);
    assert_eq!(
        &f.bytes()[8..17],
        &[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99]
    );
    assert!(f.bytes()[17..].iter().all(|&b| b == 0));
}

#[test]
fn direct_frame_last_f75_slot_lands_at_its_index() {
    // Right Arrow is LED 89: triplet at 8 + 89 * 3 = 275. Gaps stay zero.
    let mut colors = vec![Rgb::default(); 90];
    colors[89] = Rgb::new(0xAA, 0xBB, 0xCC);
    let f = direct_frame(&colors);
    assert_eq!(&f.bytes()[275..278], &[0xAA, 0xBB, 0xCC]);
    assert!(f.bytes()[278..].iter().all(|&b| b == 0));
}

#[test]
#[should_panic]
fn direct_frame_rejects_more_leds_than_fit() {
    let _ = direct_frame(&vec![Rgb::default(); MAX_DIRECT_LEDS + 1]);
}

#[test]
fn f75_map_has_80_unique_sparse_leds() {
    assert_eq!(F75_LED_INDEX.len(), 80);
    let mut leds: Vec<u8> = F75_LED_INDEX.iter().map(|e| e.led).collect();
    leds.sort_unstable();
    leds.dedup();
    assert_eq!(leds.len(), 80);
    assert_eq!(*leds.last().unwrap(), 89);
    for gap in [6u8, 23, 29, 41, 47, 65, 71, 75, 76, 84] {
        assert!(!leds.contains(&gap), "LED {gap} should be a gap");
    }
    // One entry per physical LED key, Fn included; usages unique apart from Fn's 0.
    let mut usages: Vec<u8> = F75_LED_INDEX
        .iter()
        .map(|e| e.usage)
        .filter(|&u| u != 0)
        .collect();
    usages.sort_unstable();
    usages.dedup();
    assert_eq!(usages.len(), 79);
}

#[test]
fn f75_led_for_usage_matches_map() {
    assert_eq!(f75_led_for_usage(0x29), Some(0)); // Esc
    assert_eq!(f75_led_for_usage(0x3A), Some(12)); // F1
    assert_eq!(f75_led_for_usage(0x2C), Some(35)); // Space, as on the dongle
    assert_eq!(f75_led_for_usage(0x4F), Some(89)); // Right Arrow
    assert_eq!(f75_led_for_usage(0x00), None); // no key / Fn has no usage
    assert_eq!(f75_led_for_usage(0xE7), None); // Right Alt: no LED on the F75 map
}

#[test]
fn f75_map_spot_checks_against_source_layout() {
    let at = |key: &str| {
        F75_LED_INDEX
            .iter()
            .find(|e| e.key == key)
            .map(|e| (e.usage, e.led))
    };
    assert_eq!(at("Esc"), Some((0x29, 0)));
    assert_eq!(at("F12"), Some((0x45, 78)));
    assert_eq!(at("Backtick"), Some((0x35, 1)));
    assert_eq!(at("Delete"), Some((0x4C, 85)));
    assert_eq!(at("Page Up"), Some((0x4B, 86)));
    assert_eq!(at("Enter"), Some((0x28, 81)));
    assert_eq!(at("Right Shift"), Some((0xE5, 70)));
    assert_eq!(at("Fn"), Some((0x00, 53)));
    assert_eq!(at("Right Ctrl"), Some((0xE4, 59)));
}
