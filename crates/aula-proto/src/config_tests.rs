#![allow(clippy::unwrap_used)]

use super::*;
use crate::Packet;

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .flat_map(|b| b.split(','))
        .filter(|b| !b.is_empty())
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn packets<const N: usize>(rows: [&str; N]) -> Vec<Packet> {
    rows.iter()
        .map(|r| Packet::parse(&hex(r)).unwrap())
        .collect()
}

#[test]
fn config_query_matches_capture() {
    // F99-handshake.pcapng frame 113; the same bytes in every capture
    // that reads the configuration.
    assert_eq!(
        config_query().bytes().as_slice(),
        hex("13 44 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 58")
    );
}

#[test]
fn config_read_reply_reassembles_to_128_bytes() {
    // F99-handshake.pcapng frames 115-133.
    let reply = packets([
        "13 44 0a 00 0e 00 03 03 01 00 00 04 04 07 00 15 20 02 00 bc",
        "13 44 0a 01 0e 01 00 00 00 01 00 02 01 00 ff 0a 00 00 00 7e",
        "13 44 0a 02 0e 03 06 00 00 00 00 00 00 00 00 00 00 00 00 7a",
        "13 44 0a 03 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 72",
        "13 44 0a 04 0e ff ff 04 47 04 47 04 47 04 47 04 47 04 47 33",
        "13 44 0a 05 0e 04 47 04 47 04 47 04 47 04 47 04 47 04 47 81",
        "13 44 0a 06 0e 04 47 04 47 04 47 04 37 04 37 04 37 04 37 42",
        "13 44 0a 07 0e 07 47 07 47 07 44 07 44 07 44 07 44 07 44 89",
        "13 44 0a 08 0e 07 44 07 44 04 04 04 04 04 34 04 04 04 04 65",
        "13 44 0a 09 02 5a a5 00 0a 01 22 17 00 02 01 28 00 2c 33 39",
    ]);
    let stream = reassemble_stream(&reply).unwrap();
    assert_eq!(stream.len(), 128);
    assert_eq!(
        &stream[..14],
        hex("00 03 03 01 00 00 04 04 07 00 15 20 02 00").as_slice()
    );
    assert_eq!(&stream[126..], hex("5a a5").as_slice());
}

#[test]
fn config_write_matches_capture() {
    // F99-7-keys-red.pcapng frames 157-193, first write round.
    // One line per packet payload, last packet short.
    let stream = hex("00 03 03 01 00 00 04 04 07 01 15 20 02 00 \
         01 00 00 00 01 00 02 01 00 ff 0a 00 00 00 \
         03 06 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         ff ff 04 47 04 47 04 47 04 47 04 47 04 47 \
         04 47 04 47 04 47 04 47 04 47 04 47 04 47 \
         04 47 04 47 04 47 04 47 04 37 04 37 04 37 \
         04 37 01 47 07 47 07 44 07 44 07 44 07 44 \
         07 44 07 44 07 44 04 00 04 04 04 34 04 04 \
         5a a5");
    let written = config_write(&stream);
    assert_eq!(written.len(), 10);
    assert_eq!(
        written[0].bytes().as_slice(),
        hex("13 04 0a 00 0e 00 03 03 01 00 00 04 04 07 01 15 20 02 00 7d")
    );
    assert_eq!(
        written[9].bytes().as_slice(),
        hex("13 04 0a 09 02 5a a5 00 00 00 00 00 00 00 00 00 00 00 00 2b")
    );
    // The written stream reassembles back to itself.
    assert_eq!(reassemble_stream(&written), Some(stream));
}

#[test]
fn reassemble_rejects_broken_streams() {
    let one = config_query();
    assert_eq!(reassemble_stream(&[]), None);
    assert_eq!(reassemble_stream(&[one]), Some(vec![]));
    let mut two = config_write(&[0u8; 15]);
    two.swap(0, 1);
    assert_eq!(reassemble_stream(&two), None);
}
