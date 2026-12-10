#![allow(clippy::unwrap_used)]

use super::*;
use crate::ColorTable;
use crate::Effect;
use crate::Keymap;
use crate::LedBlock;
use crate::RgbTable;
use crate::SleepTimer;
use crate::f75_default_color_table;
use crate::f75_default_fn_layer;
use crate::f75_default_normal_layer;
use crate::f75_default_rgb_table;

fn reply(model: u8) -> Vec<u8> {
    let mut b = vec![0u8; REPORT_LEN];
    b[0] = REPORT_ID;
    b[13] = model;
    b
}

fn patterned(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

fn with_byte(report: &WiredReport, at: usize, value: u8) -> WiredReport {
    let mut b = *report.bytes();
    b[at] = value;
    WiredReport::from_bytes(&b).unwrap()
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

#[test]
fn page_and_header_lengths_cover_one_report() {
    assert_eq!(WIRED_HEADER_LEN, 8);
    assert_eq!(WIRED_PAGE_LEN, 512);
    assert_eq!(WIRED_HEADER_LEN + WIRED_PAGE_LEN, REPORT_LEN);
}

#[test]
fn wired_command_bytes_round_trip() {
    let named = [
        (WiredCommand::GetPsd, 0x82),
        (WiredCommand::SetMatrix, 0x03),
        (WiredCommand::GetMatrix, 0x83),
        (WiredCommand::SetLed, 0x04),
        (WiredCommand::GetLed, 0x84),
        (WiredCommand::SetMacro, 0x05),
        (WiredCommand::GetMacro, 0x85),
        (WiredCommand::SetGame, 0x06),
        (WiredCommand::GetGame, 0x86),
        (WiredCommand::SetRealData, 0x08),
        (WiredCommand::GetRealData, 0x88),
        (WiredCommand::SetRgbTable, 0x0A),
        (WiredCommand::GetRgbTable, 0x8A),
        (WiredCommand::SetScreenParam, 0x0B),
    ];
    for (cmd, byte) in named {
        assert_eq!(cmd.byte(), byte);
        assert_eq!(WiredCommand::from_byte(byte), cmd);
    }
    // No named variant exists for the never-send reset byte: it, and any
    // other unnamed byte, falls through to `Other`.
    assert_eq!(WiredCommand::from_byte(0x11), WiredCommand::Other(0x11));
    assert_eq!(WiredCommand::from_byte(0x0E), WiredCommand::Other(0x0E));
    assert_eq!(WiredCommand::Other(0x42).byte(), 0x42);
}

#[test]
fn read_request_matches_detect_request() {
    assert_eq!(read_request(WiredCommand::GetPsd, 1, 6), detect_request());
    assert_eq!(
        &detect_request().bytes()[..8],
        &[0x06, 0x82, 0x01, 0x00, 0x01, 0x00, 0x06, 0x00]
    );
}

#[test]
fn read_request_frames_header_with_zero_payload() {
    let r = read_request(WiredCommand::GetLed, 0, 128);
    assert_eq!(
        &r.bytes()[..8],
        &[0x06, 0x84, 0x00, 0x00, 0x01, 0x00, 0x80, 0x00]
    );
    assert_eq!(r.command(), WiredCommand::GetLed);
    assert_eq!(r.sub(), 0);
    assert_eq!(r.total(), 1);
    assert_eq!(r.index(), 0);
    assert_eq!(r.payload_len(), 128);
    assert_eq!(r.payload().len(), 128);
    assert!(r.payload().iter().all(|&b| b == 0));
    assert!(r.bytes()[8..].iter().all(|&b| b == 0));
}

#[test]
fn from_bytes_reads_header_fields() {
    let r = WiredReport::from_bytes(detect_request().bytes()).unwrap();
    assert_eq!(r, detect_request());
    assert_eq!(r.command(), WiredCommand::GetPsd);
    assert_eq!(r.sub(), 1);
    assert_eq!(r.total(), 1);
    assert_eq!(r.index(), 0);
    assert_eq!(r.payload_len(), 6);
    assert!(r.payload().iter().all(|&b| b == 0));

    let f = WiredReport::from_bytes(direct_frame(&[Rgb::new(0x11, 0x22, 0x33)]).bytes()).unwrap();
    assert_eq!(f.command(), WiredCommand::SetRealData);
    assert_eq!(f.sub(), 0);
    assert_eq!(f.total(), 1);
    assert_eq!(f.index(), 0);
    assert_eq!(f.payload_len(), 378);
    assert_eq!(&f.payload()[..3], &[0x11, 0x22, 0x33]);
}

#[test]
fn from_bytes_rejects_bad_length_report_id_and_payload_length() {
    assert_eq!(
        WiredReport::from_bytes(&[]),
        Err(WiredParseError::Length(0))
    );
    assert_eq!(
        WiredReport::from_bytes(&vec![0u8; REPORT_LEN - 1]),
        Err(WiredParseError::Length(REPORT_LEN - 1))
    );
    assert_eq!(
        WiredReport::from_bytes(&vec![0u8; REPORT_LEN + 1]),
        Err(WiredParseError::Length(REPORT_LEN + 1))
    );

    let mut b = *detect_request().bytes();
    b[0] = 0x13;
    assert_eq!(
        WiredReport::from_bytes(&b),
        Err(WiredParseError::ReportId(0x13))
    );

    let mut b = *detect_request().bytes();
    b[6..8].copy_from_slice(&513u16.to_le_bytes());
    assert_eq!(
        WiredReport::from_bytes(&b),
        Err(WiredParseError::PayloadLength(513))
    );
    b[6..8].copy_from_slice(&u16::MAX.to_le_bytes());
    assert_eq!(
        WiredReport::from_bytes(&b),
        Err(WiredParseError::PayloadLength(usize::from(u16::MAX)))
    );
}

#[test]
fn encode_pages_empty_data_yields_one_empty_page() {
    let pages = encode_pages(WiredCommand::SetLed, 0, &[]);
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].total(), 1);
    assert_eq!(pages[0].index(), 0);
    assert_eq!(pages[0].payload_len(), 0);
    assert!(pages[0].payload().is_empty());
    assert_eq!(
        &pages[0].bytes()[..8],
        &[0x06, 0x04, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]
    );
    assert_eq!(decode_pages(&pages).unwrap(), Vec::<u8>::new());
}

#[test]
fn encode_decode_single_page_round_trip() {
    let data = [0xDE, 0xAD, 0xBE, 0xEF, 0x42];
    let pages = encode_pages(WiredCommand::SetMatrix, 2, &data);
    assert_eq!(pages.len(), 1);
    assert_eq!(
        &pages[0].bytes()[..8],
        &[0x06, 0x03, 0x02, 0x00, 0x01, 0x00, 0x05, 0x00]
    );
    assert_eq!(pages[0].payload(), &data);
    assert!(pages[0].bytes()[13..].iter().all(|&b| b == 0));
    assert_eq!(decode_pages(&pages).unwrap(), data);
    // Every encoded page parses back to itself.
    assert_eq!(WiredReport::from_bytes(pages[0].bytes()).unwrap(), pages[0]);
}

#[test]
fn encode_decode_128_byte_block_round_trip() {
    let data = patterned(128);
    let pages = encode_pages(WiredCommand::SetLed, 0, &data);
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].payload_len(), 128);
    assert_eq!(decode_pages(&pages).unwrap(), data);
}

#[test]
fn encode_decode_504_byte_matrix_round_trip() {
    let data = patterned(504);
    let pages = encode_pages(WiredCommand::SetMatrix, 1, &data);
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].payload_len(), 504);
    assert_eq!(decode_pages(&pages).unwrap(), data);
}

#[test]
fn encode_decode_page_boundaries_round_trip() {
    let data = patterned(WIRED_PAGE_LEN);
    let pages = encode_pages(WiredCommand::SetMacro, 0, &data);
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].payload_len(), WIRED_PAGE_LEN);
    assert_eq!(decode_pages(&pages).unwrap(), data);

    let data = patterned(WIRED_PAGE_LEN + 1);
    let pages = encode_pages(WiredCommand::SetMacro, 0, &data);
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[1].payload_len(), 1);
    assert_eq!(pages[1].index(), 1);
    assert_eq!(decode_pages(&pages).unwrap(), data);
}

#[test]
fn encode_decode_4096_byte_buffer_is_eight_pages() {
    let data = patterned(4096);
    let pages = encode_pages(WiredCommand::SetMacro, 3, &data);
    assert_eq!(pages.len(), 8);
    for (index, page) in pages.iter().enumerate() {
        assert_eq!(page.command(), WiredCommand::SetMacro);
        assert_eq!(page.sub(), 3);
        assert_eq!(page.total(), 8);
        assert_eq!(page.index(), index as u8);
        assert_eq!(page.payload_len(), WIRED_PAGE_LEN);
        assert_eq!(WiredReport::from_bytes(page.bytes()).unwrap(), *page);
    }
    assert_eq!(decode_pages(&pages).unwrap(), data);
}

#[test]
fn decode_pages_places_pages_by_index_not_arrival_order() {
    let data = patterned(4096);
    let mut pages = encode_pages(WiredCommand::GetMacro, 0, &data);
    pages.reverse();
    assert_eq!(decode_pages(&pages).unwrap(), data);
}

#[test]
#[should_panic]
fn encode_pages_rejects_more_than_255_pages() {
    let _ = encode_pages(WiredCommand::SetMacro, 0, &vec![0u8; WIRED_PAGE_LEN * 256]);
}

#[test]
fn decode_pages_rejects_empty_sequence() {
    assert_eq!(decode_pages(&[]), Err(WiredParseError::EmptyPages));
}

#[test]
fn decode_pages_rejects_command_mismatch() {
    let mut pages = encode_pages(WiredCommand::GetMatrix, 0, &patterned(600));
    pages[1] = encode_pages(WiredCommand::SetMatrix, 0, &[1, 2, 3])[0];
    assert_eq!(
        decode_pages(&pages),
        Err(WiredParseError::CommandMismatch {
            expected: WiredCommand::GetMatrix,
            found: WiredCommand::SetMatrix,
        })
    );
}

#[test]
fn decode_pages_rejects_total_mismatch() {
    let mut pages = encode_pages(WiredCommand::GetMatrix, 0, &patterned(1200));
    pages[2] = with_byte(&pages[2], 4, 2);
    assert_eq!(
        decode_pages(&pages),
        Err(WiredParseError::TotalMismatch {
            expected: 3,
            found: 2,
        })
    );
}

#[test]
fn decode_pages_rejects_overlong_sequence() {
    let mut pages = encode_pages(WiredCommand::GetMatrix, 0, &patterned(1200));
    pages.push(pages[0]);
    assert_eq!(
        decode_pages(&pages),
        Err(WiredParseError::PageCountMismatch {
            expected: 3,
            found: 4,
        })
    );
}

#[test]
fn decode_pages_rejects_zero_total() {
    let pages = vec![with_byte(
        &encode_pages(WiredCommand::GetLed, 0, &[1])[0],
        4,
        0,
    )];
    assert_eq!(
        decode_pages(&pages),
        Err(WiredParseError::PageCountMismatch {
            expected: 0,
            found: 1,
        })
    );
}

#[test]
fn decode_pages_rejects_duplicate_page() {
    let mut pages = encode_pages(WiredCommand::GetMatrix, 0, &patterned(1200));
    pages[2] = pages[0];
    assert_eq!(decode_pages(&pages), Err(WiredParseError::DuplicatePage(0)));
}

#[test]
fn decode_pages_rejects_out_of_range_index() {
    let mut pages = encode_pages(WiredCommand::GetMatrix, 0, &patterned(1200));
    pages[2] = with_byte(&pages[2], 5, 3);
    assert_eq!(
        decode_pages(&pages),
        Err(WiredParseError::InvalidPageIndex { index: 3, total: 3 })
    );
}

#[test]
fn decode_pages_rejects_missing_page() {
    let pages = encode_pages(WiredCommand::GetMatrix, 0, &patterned(1200));
    let short = [pages[0], pages[2]];
    assert_eq!(decode_pages(&short), Err(WiredParseError::MissingPage(1)));
}

// Real F75 wired read-only readback (research/f75-wired-readback.md).
const PSD_HEX: &str = "0300000000cd";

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

const LED_HEX: &str = concat!(
    "000303020000040407000f200100000000000100020100ff0200010001000301",
    "000000000000000000000000000000000000000000000000ffff093504370537",
    "0837093700370837093709370937083506370937093709370237043709370937",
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

const COLORS384_HEX: &str = concat!(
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
    "0000000000000000000000000000000000000000000000000000ff0000000000"
);

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn reply_report(header: [u8; 8], payload: &[u8]) -> WiredReport {
    let mut b = vec![0u8; REPORT_LEN];
    b[..8].copy_from_slice(&header);
    b[8..8 + payload.len()].copy_from_slice(payload);
    WiredReport::from_bytes(&b).unwrap()
}

#[test]
fn wired_psd_readback_parses_as_f75() {
    let payload = unhex(PSD_HEX);
    assert_eq!(payload.len(), 6);
    let reply = reply_report([0x06, 0x82, 0x01, 0x00, 0x01, 0x00, 0x06, 0x00], &payload);
    assert_eq!(reply.command(), WiredCommand::GetPsd);
    assert_eq!(reply.sub(), 1);
    assert_eq!(reply.total(), 1);
    assert_eq!(reply.index(), 0);
    assert_eq!(reply.payload_len(), 6);
    assert_eq!(reply.payload(), payload.as_slice());
    assert_eq!(reply.bytes()[13], 0xCD);
    assert_eq!(parse_model(reply.bytes()), Some(Model::F75));
}

#[test]
fn wired_led_readback_decodes_as_windmill_led_block() {
    let payload = unhex(LED_HEX);
    assert_eq!(payload.len(), 128);
    assert_eq!(&payload[126..], &[0x5A, 0xA5]);
    let reply = reply_report([0x06, 0x84, 0x00, 0x00, 0x01, 0x00, 0x80, 0x00], &payload);
    assert_eq!(reply.command(), WiredCommand::GetLed);
    assert_eq!(reply.sub(), 0);
    assert_eq!(reply.total(), 1);
    assert_eq!(reply.index(), 0);
    assert_eq!(reply.payload_len(), 128);
    assert_eq!(reply.payload(), payload.as_slice());
    let block = LedBlock::parse(reply.payload()).unwrap();
    assert_eq!(block.mode, Effect::Windmill);
    assert_eq!(block.sleep, SleepTimer::Sec60);
    assert_eq!(block.sleep.raw(), 2);
    assert_eq!(block.sleep.seconds(), Some(60));
    assert_eq!(block.footer, [0x5A, 0xA5]);
    let slot = block.slot(Effect::Windmill).unwrap();
    assert_eq!((slot.brightness, slot.speed, slot.color_index), (9, 3, 7));
    assert_eq!(&block.encode()[..], reply.payload());
}

#[test]
fn wired_matrix_readbacks_decode_as_normal_and_fn_layers() {
    let matrix0 = unhex(MATRIX0_HEX);
    let matrix1 = unhex(MATRIX1_HEX);
    assert_eq!(matrix0.len(), 504);
    assert_eq!(matrix1.len(), 504);

    let reply0 = reply_report([0x06, 0x83, 0x00, 0x00, 0x01, 0x00, 0xF8, 0x01], &matrix0);
    assert_eq!(reply0.command(), WiredCommand::GetMatrix);
    assert_eq!(reply0.sub(), 0);
    assert_eq!(reply0.payload_len(), 504);
    assert_eq!(reply0.payload(), matrix0.as_slice());
    assert_eq!(
        Keymap::parse(reply0.payload()).unwrap(),
        f75_default_normal_layer()
    );

    let reply1 = reply_report([0x06, 0x83, 0x01, 0x00, 0x01, 0x00, 0xF8, 0x01], &matrix1);
    assert_eq!(reply1.command(), WiredCommand::GetMatrix);
    assert_eq!(reply1.sub(), 1);
    assert_eq!(reply1.payload_len(), 504);
    assert_eq!(reply1.payload(), matrix1.as_slice());
    assert_eq!(
        Keymap::parse(reply1.payload()).unwrap(),
        f75_default_fn_layer()
    );

    // A 512-byte request on sub 0 returns the same 504 matrix bytes, then
    // six zero bytes and the `5a a5` footer at 508..512.
    let mut matrix0_512 = matrix0.clone();
    matrix0_512.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5A, 0xA5]);
    let reply0_512 = reply_report(
        [0x06, 0x83, 0x00, 0x00, 0x01, 0x00, 0x00, 0x02],
        &matrix0_512,
    );
    assert_eq!(reply0_512.payload_len(), 512);
    assert_eq!(&reply0_512.payload()[..504], matrix0.as_slice());
    assert_eq!(
        &reply0_512.payload()[504..],
        &[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5A, 0xA5]
    );
    assert_eq!(
        Keymap::parse(&reply0_512.payload()[..504]).unwrap(),
        f75_default_normal_layer()
    );
}

#[test]
fn wired_game_readback_decodes_as_color_table_with_nine_blue_keys() {
    let colors384 = unhex(COLORS384_HEX);
    assert_eq!(colors384.len(), 384);
    let reply384 = reply_report([0x06, 0x86, 0x00, 0x00, 0x01, 0x00, 0x80, 0x01], &colors384);
    assert_eq!(reply384.command(), WiredCommand::GetGame);
    assert_eq!(reply384.sub(), 0);
    assert_eq!(reply384.payload_len(), 384);
    assert_eq!(
        &reply384.payload()[378..],
        &[0xFF, 0x00, 0x00, 0x00, 0x00, 0x00]
    );

    let table = ColorTable::parse(&reply384.payload()[..378]).unwrap();
    assert_eq!(table, f75_default_color_table());

    let reply378 = reply_report(
        [0x06, 0x86, 0x00, 0x00, 0x01, 0x00, 0x7A, 0x01],
        &colors384[..378],
    );
    assert_eq!(reply378.payload_len(), 378);
    assert_eq!(ColorTable::parse(reply378.payload()).unwrap(), table);

    let blue: Vec<usize> = table
        .colors
        .iter()
        .enumerate()
        .filter(|(_, color)| **color == Rgb::new(0, 0, 0xFF))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(blue.as_slice(), &[0, 9, 14, 15, 21, 77, 82, 83, 89]);
}

#[test]
fn wired_rgb_table_readback_decodes() {
    let payload = unhex(RGB_HEX);
    assert_eq!(payload.len(), 490);
    assert_eq!(&payload[483..], &[0x03, 0x00, 0x00, 0x00, 0x00, 0xCD, 0x01]);
    let reply = reply_report([0x06, 0x8A, 0x00, 0x00, 0x01, 0x00, 0xEA, 0x01], &payload);
    assert_eq!(reply.command(), WiredCommand::GetRgbTable);
    assert_eq!(reply.sub(), 0);
    assert_eq!(reply.total(), 1);
    assert_eq!(reply.index(), 0);
    assert_eq!(reply.payload_len(), 490);
    assert_eq!(reply.payload(), payload.as_slice());
    let table = RgbTable::parse(reply.payload()).unwrap();
    assert_eq!(table, f75_default_rgb_table());
    assert_eq!(table.trailer, [0x03, 0x00, 0x00, 0x00, 0x00, 0xCD, 0x01]);
    assert_eq!(table.palettes[0][0], Rgb::new(0xFF, 0x00, 0x00));
    assert_eq!(table.palettes[0][2], Rgb::new(0x00, 0x00, 0xFF));
    assert_eq!(&table.encode()[..], reply.payload());
}

#[test]
fn read_page_request_frames_macro_page_headers() {
    for idx in 0u8..8 {
        let r = read_page_request(WiredCommand::GetMacro, 0, 8, idx, 512);
        assert_eq!(
            &r.bytes()[..8],
            &[0x06, 0x85, 0x00, 0x00, 0x08, idx, 0x00, 0x02]
        );
        assert_eq!(r.command(), WiredCommand::GetMacro);
        assert_eq!(r.sub(), 0);
        assert_eq!(r.total(), 8);
        assert_eq!(r.index(), idx);
        assert_eq!(r.payload_len(), 512);
        assert_eq!(r.payload().len(), 512);
        assert!(r.payload().iter().all(|&b| b == 0));
        assert!(r.bytes()[8..].iter().all(|&b| b == 0));
    }
    assert_eq!(
        read_page_request(WiredCommand::GetMacro, 0, 1, 0, 512),
        read_request(WiredCommand::GetMacro, 0, 512)
    );
}
