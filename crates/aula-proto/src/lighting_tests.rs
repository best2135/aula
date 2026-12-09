#![allow(clippy::unwrap_used)]

use super::*;

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

fn packet(head: &str) -> Vec<u8> {
    // Captures list the leading bytes; the rest of the payload is zero.
    let mut b = hex(head);
    let sum = *b.last().unwrap();
    b.pop();
    b.resize(19, 0);
    b.push(sum);
    b
}

#[test]
fn solid_red_matches_capture() {
    assert_eq!(
        solid(Rgb::new(0xff, 0, 0)).bytes().as_slice(),
        packet("13 88 01 00 23 ff be")
    );
}

#[test]
fn one_key_matches_capture() {
    let p = per_key([(Rgb::new(0, 0, 0x8b), &[0x2c][..])]);
    assert_eq!(p.len(), 1);
    assert_eq!(
        p[0].bytes().as_slice(),
        packet("13 88 01 00 15 00 00 8b 01 2c 69")
    );
}

#[test]
fn two_packet_stream_matches_capture() {
    let p = per_key([
        (
            Rgb::new(0x00, 0x1c, 0xe7),
            &[0x2b, 0x31, 0x26, 0x32, 0x27, 0x2d][..],
        ),
        (Rgb::new(0x00, 0x9f, 0xff), &[0x2c][..]),
    ]);
    assert_eq!(p.len(), 2);
    assert_eq!(
        p[0].bytes().as_slice(),
        hex("13 88 02 00 1e 00 1c e7 06 2b 31 26 32 27 2d 00 9f ff 01 6b")
    );
    assert_eq!(p[1].bytes().as_slice(), packet("13 88 02 01 11 2c db"));
}
