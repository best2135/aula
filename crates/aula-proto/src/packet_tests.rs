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
