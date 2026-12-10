#![allow(clippy::unwrap_used)]

use super::*;
use crate::Model;
use crate::model_query;

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

#[test]
fn model_query_matches_captured_bytes() {
    assert_eq!(
        model_query().bytes().as_slice(),
        hex("13 05 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 19")
    );
}

#[test]
fn f75_model_reply_parses() {
    // Read from a real F75 over the dongle.
    let reply = hex("13 05 01 00 0a 03 00 00 00 00 cd 01 00 00 00 00 00 00 00 f4");
    let p = Packet::parse(&reply).unwrap();
    assert_eq!(Model::from_reply(&p), Some(Model::F75));
}

#[test]
fn every_named_command_byte_round_trips() {
    // One variant per named byte, in both directions.
    let named = [
        (Command::SetMatrix, 0x01),
        (Command::SetColors, 0x02),
        (Command::SetMacro, 0x03),
        (Command::SetLed, 0x04),
        (Command::ModelId, 0x05),
        (Command::Online, 0x07),
        (Command::SetRgbTable, 0x09),
        (Command::Event, 0x0a),
        (Command::GetMatrix, 0x41),
        (Command::GetColors, 0x42),
        (Command::GetMacro, 0x43),
        (Command::GetLed, 0x44),
        (Command::GetRgbTable, 0x49),
        (Command::GetStatus, 0x4a),
        (Command::Realtime, 0x88),
    ];
    for (command, byte) in named {
        assert_eq!(command.byte(), byte);
        assert_eq!(Command::from_byte(byte), command);
        assert_eq!(Command::from_byte(byte).byte(), byte);
    }
    // Unnamed bytes keep their value.
    assert_eq!(Command::from_byte(0x7f), Command::Other(0x7f));
    assert_eq!(Command::Other(0x7f).byte(), 0x7f);
    // Set/get pairs differ only in bit 6.
    for set in [
        Command::SetMatrix,
        Command::SetColors,
        Command::SetMacro,
        Command::SetLed,
        Command::SetRgbTable,
    ] {
        let get = set.get_partner().unwrap();
        assert_eq!(get.byte(), set.byte() | 0x40);
        assert!(get.is_get());
        assert!(!set.is_get());
    }
}

#[test]
fn parse_rejects_bad_checksum() {
    let mut reply = hex("13 05 01 00 0a 03 00 00 00 00 cd 01 00 00 00 00 00 00 00 f4");
    reply[19] = 0;
    assert_eq!(
        Packet::parse(&reply),
        Err(ParseError::Checksum {
            expected: 0xf4,
            found: 0
        })
    );
}

#[test]
fn parse_rejects_wrong_length_and_report_id() {
    assert_eq!(Packet::parse(&[0x13; 8]), Err(ParseError::Length(8)));
    let mut p = *model_query().bytes();
    p[0] = 0x06;
    assert_eq!(Packet::parse(&p), Err(ParseError::ReportId(0x06)));
}
