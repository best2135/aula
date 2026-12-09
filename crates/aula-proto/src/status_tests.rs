#![allow(clippy::unwrap_used)]

use super::*;
use crate::packet::Packet;

fn unhex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

#[test]
fn online_reply_from_readback() {
    // 13 07 01 00 01 01 .. 1d, from a real F75.
    let p = Packet::parse(&unhex(
        "13 07 01 00 01 01 00 00 00 00 00 00 00 00 00 00 00 00 00 1d",
    ))
    .unwrap();
    assert_eq!(Online::from_packet(&p), Some(Online::Awake));
    assert_eq!(Online::from_payload(&[1]), Online::Awake);
    assert_eq!(Online::from_payload(&[0]), Online::Asleep);
    assert_eq!(Online::from_payload(&[]), Online::Asleep);
    assert!(Online::Awake.is_awake());
}

#[test]
fn status_reply_from_readback() {
    // 13 4a 01 00 02 55 01 .. b6: battery 85 (0x55), second byte 1.
    let p = Packet::parse(&unhex(
        "13 4a 01 00 02 55 01 00 00 00 00 00 00 00 00 00 00 00 00 b6",
    ))
    .unwrap();
    assert_eq!(
        Status::from_packet(&p),
        Some(Status {
            battery_percent: 85,
            second: 1
        })
    );
    assert_eq!(Status::from_payload(&[101, 1]), None);
    assert_eq!(Status::from_payload(&[]), None);
    assert_eq!(
        Status::from_payload(&[42]),
        Some(Status {
            battery_percent: 42,
            second: 0
        })
    );
}

#[test]
fn event_packet_decoding() {
    // Byte 5 = 2 (online change), byte 6 = 1 (awake).
    let p = Packet::new(Command::Event, 1, 0, 0, &[2, 1]);
    assert_eq!(
        Event::from_packet(&p),
        Some(Event::OnlineChanged { online: true })
    );
    let p = Packet::new(Command::Event, 1, 0, 0, &[2, 0]);
    assert_eq!(
        Event::from_packet(&p),
        Some(Event::OnlineChanged { online: false })
    );
    let p = Packet::new(Command::Event, 1, 0, 0, &[9, 7]);
    assert_eq!(
        Event::from_packet(&p),
        Some(Event::Other { sub: 9, value: 7 })
    );
    let p = Packet::new(Command::GetStatus, 1, 0, 0, &[2, 1]);
    assert_eq!(Event::from_packet(&p), None);
    assert_eq!(Status::from_packet(&p), None);
}
