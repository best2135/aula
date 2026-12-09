#![allow(clippy::unwrap_used)]

use super::*;
use crate::packet::Packet;

fn unhex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).unwrap())
        .collect()
}

#[test]
fn online_query_matches_capture() {
    // F99-handshake.pcapng frame 71; the same bytes in every capture.
    assert_eq!(
        online_query().bytes().as_slice(),
        unhex("13 07 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 1b").as_slice()
    );
    // The query itself is not a reply.
    assert_eq!(Online::from_packet(&online_query()), None);
}

#[test]
fn f99_online_reply_byte_matches_capture() {
    // Reply when the link was already up (F99-handshake.pcapng frame 73).
    let ready = unhex("13 07 01 00 01 01 00 00 00 00 00 00 00 00 00 00 00 00 00 1d");
    assert_eq!(
        Online::from_packet(&Packet::parse(&ready).unwrap()),
        Some(Online::Awake)
    );
    // Reply when it was not (F99-red-sound-waves.pcapng frame 39).
    let not_ready = unhex("13 07 01 00 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 1c");
    assert_eq!(
        Online::from_packet(&Packet::parse(&not_ready).unwrap()),
        Some(Online::Asleep)
    );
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
fn status_query_matches_request_shape() {
    // One packet, no payload: 13 4a 01 00 00 ..00, checksum 0x5e.
    assert_eq!(
        status_query().bytes().as_slice(),
        unhex("13 4a 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 5e").as_slice()
    );
    // The query itself is not a reply.
    assert_eq!(Status::from_packet(&status_query()), None);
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
    let p = Packet::new(Command::GetStatus, 1, 0, 0, &[2, 1]);
    assert_eq!(Event::from_packet(&p), None);
    assert_eq!(Status::from_packet(&p), None);
}

#[test]
fn event_capture_payloads_decode() {
    // `02 01 00 00`: link up, unsolicited once per capture, before or
    // after the hello (F99-handshake.pcapng frame 37).
    let p = Packet::new(Command::Event, 1, 0, 4, &[2, 1, 0, 0]);
    assert_eq!(
        Event::from_packet(&p),
        Some(Event::OnlineChanged { online: true })
    );
    // `05 <v> 01 00`: about 2 ms after each model ID reply; v was
    // 0x53..0x5d across captures (F99-handshake.pcapng frame 79).
    for v in [0x53, 0x5d] {
        let p = Packet::new(Command::Event, 1, 0, 4, &[5, v, 1, 0]);
        assert_eq!(Event::from_packet(&p), Some(Event::ModelReply { value: v }));
    }
    // `07 00 00 00`: after each 0x02 write (F99-7-keys-red.pcapng
    // frame 309 and following).
    let p = Packet::new(Command::Event, 1, 0, 4, &[7, 0, 0, 0]);
    assert_eq!(Event::from_packet(&p), Some(Event::ColorsWritten));
}

#[test]
fn event_unknown_payloads_are_kept_raw() {
    for payload in [&[9, 7][..], &[5, 0x5d, 0, 0][..], &[7, 0, 0, 1][..]] {
        let p = Packet::new(Command::Event, 1, 0, 0, payload);
        let mut raw = [0u8; 14];
        raw[..payload.len()].copy_from_slice(payload);
        assert_eq!(Event::from_packet(&p), Some(Event::Unknown(raw)));
    }
}
