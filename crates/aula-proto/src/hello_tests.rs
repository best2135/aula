#![allow(clippy::unwrap_used)]

use super::*;

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

#[test]
fn hello_query_matches_capture() {
    // F99-handshake.pcapng frame 71; the same bytes in every capture.
    assert_eq!(
        hello_query().bytes().as_slice(),
        hex("13 07 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 1b")
    );
}

#[test]
fn hello_ready_reads_reply_byte() {
    // Reply when the link was already up (F99-handshake.pcapng frame 73).
    let ready = hex("13 07 01 00 01 01 00 00 00 00 00 00 00 00 00 00 00 00 00 1d");
    assert_eq!(hello_ready(&Packet::parse(&ready).unwrap()), Some(true));
    // Reply when it was not (F99-red-sound-waves.pcapng frame 39).
    let not_ready = hex("13 07 01 00 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 1c");
    assert_eq!(
        hello_ready(&Packet::parse(&not_ready).unwrap()),
        Some(false)
    );
    // The query itself is not a reply.
    assert_eq!(hello_ready(&hello_query()), None);
}
