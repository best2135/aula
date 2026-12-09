#![allow(clippy::unwrap_used)]

use super::*;
use crate::packet::Packet;

fn unhex(s: &str) -> Vec<u8> {
    if s.contains(char::is_whitespace) {
        s.split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect()
    } else {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }
}

fn pkt(hex: &str) -> Packet {
    Packet::parse(&unhex(hex)).unwrap()
}

// The ten reply packets of the LED block read (0x44) from a real F75.
const LED_PACKETS: [&str; 10] = [
    "13440a000e000303020000040407000f200100b6",
    "13440a010e010000000100020100ff0200010077",
    "13440a020e010003010000000000000000000076",
    "13440a030e000000000000000000000000000072",
    "13440a040effff093504370537083709370037dc",
    "13440a050e08370937093709370835063709372d",
    "13440a060e093702370237043709370937093722",
    "13440a070e074707470744074407440744074489",
    "13440a080e07440744040904040404040404043a",
    "13440a09025aa50000000000000000000000006b",
];

fn start_read() -> ReadState {
    let (state, effects) = read_step(
        ReadState::Idle,
        ReadEvent::Start {
            command: Command::GetLed,
            sub: 0,
        },
    );
    assert_eq!(effects.len(), 1);
    match effects[0] {
        ReadEffect::Send(p) => {
            assert_eq!(p.command(), Command::GetLed);
            assert_eq!((p.total(), p.index(), p.byte4()), (1, 0, 0));
        }
    }
    state
}

#[test]
fn read_reassembles_led_reply_packets() {
    let mut state = start_read();
    for (i, hex) in LED_PACKETS.iter().enumerate() {
        let (next, effects) = read_step(state, ReadEvent::Reply(pkt(hex)));
        assert!(effects.is_empty(), "packet {i}");
        state = next;
    }
    match state {
        ReadState::Done(data) => {
            assert_eq!(data.len(), 128);
            assert_eq!(data[0x0a], 15);
            assert_eq!(&data[0x7e..], &[0x5a, 0xa5]);
        }
        other => panic!("expected Done, got {other:?}"),
    }
}

#[test]
fn read_ignores_other_commands() {
    let state = start_read();
    // A matrix reply (0x41) arriving during an LED read is ignored.
    // (First packet of a real matrix0 reply.)
    let other = pkt("134124000e00000029000000350000002b00000f");
    let (next, effects) = read_step(state.clone(), ReadEvent::Reply(other));
    assert!(effects.is_empty());
    assert_eq!(next, state);
}

#[test]
fn read_retries_on_timeout_then_fails() {
    let mut state = start_read();
    for expect_attempt in 2..=3u8 {
        let (next, effects) = read_step(state, ReadEvent::Timeout);
        assert_eq!(effects.len(), 1);
        match &next {
            ReadState::Awaiting { attempt, .. } => assert_eq!(*attempt, expect_attempt),
            other => panic!("expected Awaiting, got {other:?}"),
        }
        state = next;
    }
    let (next, effects) = read_step(state, ReadEvent::Timeout);
    assert!(effects.is_empty());
    assert_eq!(
        next,
        ReadState::Failed(TransferError::ReadFailed {
            command: 0x44,
            sub: 0
        })
    );
}

#[test]
fn read_retries_when_last_packet_arrives_first_missing_parts() {
    let mut state = start_read();
    // Feed the final packet (index 9) first. As in the source, this ends
    // the attempt (the last index arrived but parts are missing) and a
    // fresh request is sent; feeding all packets then completes it.
    let (next, effects) = read_step(state, ReadEvent::Reply(pkt(LED_PACKETS[9])));
    assert_eq!(effects.len(), 1);
    match &next {
        ReadState::Awaiting { attempt, total, .. } => {
            assert_eq!(*attempt, 2);
            assert_eq!(*total, None);
        }
        other => panic!("expected Awaiting retry, got {other:?}"),
    }
    state = next;
    for hex in LED_PACKETS.iter() {
        let (next, _) = read_step(state, ReadEvent::Reply(pkt(hex)));
        state = next;
    }
    assert!(matches!(state, ReadState::Done(_)));
}

#[test]
fn get_request_matches_source_framing() {
    let p = get_request(Command::GetLed, 0);
    assert_eq!(
        p.bytes().as_slice(),
        &unhex("13 44 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 58")[..]
    );
    let p = get_request(Command::GetMatrix, 1);
    assert_eq!(p.byte4(), 0x10);
}

fn ack(command: Command, index: u8) -> Packet {
    Packet::new(command, 1, index, 0, &[])
}

#[test]
fn write_sends_each_packet_after_ack() {
    let data: Vec<u8> = (0..128u8).collect();
    let (mut state, effects) = write_step(
        WriteState::Idle,
        WriteEvent::Start {
            command: Command::SetLed,
            sub: 0,
            data: data.clone(),
        },
    );
    assert_eq!(effects.len(), 1);
    for idx in 0..10u8 {
        match &state {
            WriteState::AwaitingAck { index, .. } => assert_eq!(*index, idx as usize),
            other => panic!("expected AwaitingAck, got {other:?}"),
        }
        let (next, effects) = write_step(state, WriteEvent::Reply(ack(Command::SetLed, idx)));
        if idx < 9 {
            assert_eq!(effects.len(), 1);
            match effects[0] {
                WriteEffect::Send(p) => {
                    assert_eq!(p.index(), idx + 1);
                    assert_eq!(p.total(), 10);
                }
            }
        } else {
            assert!(effects.is_empty());
            assert_eq!(next, WriteState::Done);
        }
        state = next;
    }
}

#[test]
fn write_retries_wrong_ack_and_timeout() {
    let data = vec![7u8; 20];
    let (state, _) = write_step(
        WriteState::Idle,
        WriteEvent::Start {
            command: Command::SetColors,
            sub: 0,
            data: data.clone(),
        },
    );
    // Wrong index in the ack: resend packet 0.
    let (state, effects) = write_step(state, WriteEvent::Reply(ack(Command::SetColors, 1)));
    assert_eq!(effects.len(), 1);
    match &state {
        WriteState::AwaitingAck { attempt, index, .. } => {
            assert_eq!(*attempt, 2);
            assert_eq!(*index, 0);
        }
        other => panic!("expected AwaitingAck, got {other:?}"),
    }
    // Another command's packet is ignored.
    let other = Packet::new(Command::SetLed, 1, 0, 0, &[]);
    let (state2, effects2) = write_step(state.clone(), WriteEvent::Reply(other));
    assert!(effects2.is_empty());
    assert_eq!(state2, state);
    // Timeout also resends.
    let (state, _) = write_step(state, WriteEvent::Timeout);
    match state {
        WriteState::AwaitingAck { attempt, .. } => assert_eq!(attempt, 3),
        other => panic!("expected AwaitingAck, got {other:?}"),
    }
}

#[test]
fn write_empty_data_is_done_without_packets() {
    let (state, effects) = write_step(
        WriteState::Idle,
        WriteEvent::Start {
            command: Command::SetLed,
            sub: 0,
            data: Vec::new(),
        },
    );
    assert_eq!(state, WriteState::Done);
    assert!(effects.is_empty());
}

#[test]
fn write_packets_chunk_fields() {
    let data = vec![0xabu8; 504];
    let packets = write_packets(Command::SetMatrix, 1, &data);
    assert_eq!(packets.len(), 36);
    assert_eq!(packets[0].total(), 36);
    assert_eq!(packets[0].byte4(), 0x1e);
    assert_eq!(packets[35].index(), 35);
    // 504 = 35*14 + 14, so the last packet is also full.
    assert_eq!(packets[35].byte4() & 0x0f, 14);
    assert_eq!(packet_count(0), 0);
    assert_eq!(packet_count(1), 1);
    assert_eq!(packet_count(14), 1);
    assert_eq!(packet_count(15), 2);
}

#[test]
fn realtime_packets_and_groups() {
    let packets = realtime_packets(REALTIME_SOLID, &[0xff, 0, 0]);
    assert_eq!(packets.len(), 1);
    assert_eq!(packets[0].command(), Command::Realtime);
    assert_eq!(packets[0].byte4(), 0x23);
    assert_eq!(&packets[0].payload()[..3], &[0xff, 0, 0]);

    let groups = encode_realtime_groups([(Rgb::new(1, 2, 3), &[0u8, 35, 53][..])]).unwrap();
    assert_eq!(groups, vec![1, 2, 3, 3, 0, 35, 53]);
    let packets = realtime_packets(REALTIME_PER_KEY, &groups);
    assert_eq!(packets[0].byte4(), 0x17);

    let big: Vec<u8> = (0..250).map(|i| i as u8).collect();
    let err = encode_realtime_groups([(Rgb::new(9, 9, 9), &big[..])]).unwrap_err();
    assert_eq!(err, GroupsError::TooLarge(4 + 250));
    assert_eq!(PACKET_GAP_MS, 10);
    assert_eq!(RT_MAX, 200);
}

// F99 capture fixtures formerly behind `config_query` / `config_write` /
// `reassemble_stream`, re-pointed at the transfer state machines. The
// captures prove the same framing the F75 spec describes: one empty
// request packet, a 128-byte multi-packet reply, and a write whose
// every packet is echoed back byte-identical.

#[test]
fn f99_config_query_matches_capture() {
    // F99-handshake.pcapng frame 113; the same bytes in every capture
    // that reads the configuration.
    assert_eq!(
        get_request(Command::GetLed, 0).bytes().as_slice(),
        &unhex("13 44 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 58")[..]
    );
}

#[test]
fn f99_config_read_reply_reassembles_to_128_bytes() {
    // F99-handshake.pcapng frames 115-133.
    let reply = [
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
    ];
    let mut state = start_read();
    for hex in reply {
        let (next, effects) = read_step(state, ReadEvent::Reply(pkt(hex)));
        assert!(effects.is_empty());
        state = next;
    }
    match state {
        ReadState::Done(stream) => {
            assert_eq!(stream.len(), 128);
            assert_eq!(
                &stream[..14],
                unhex("00 03 03 01 00 00 04 04 07 00 15 20 02 00").as_slice()
            );
            assert_eq!(&stream[126..], &[0x5a, 0xa5]);
            assert!(crate::LedBlock::parse(&stream).is_ok());
        }
        other => panic!("expected Done, got {other:?}"),
    }
}

#[test]
fn f99_config_write_echoes_per_packet() {
    // F99-7-keys-red.pcapng frames 157-193, first write round.
    let stream = unhex(
        "00 03 03 01 00 00 04 04 07 01 15 20 02 00 \
         01 00 00 00 01 00 02 01 00 ff 0a 00 00 00 \
         03 06 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         ff ff 04 47 04 47 04 47 04 47 04 47 04 47 \
         04 47 04 47 04 47 04 47 04 47 04 47 04 47 \
         04 47 04 47 04 47 04 47 04 37 04 37 04 37 \
         04 37 01 47 07 47 07 44 07 44 07 44 07 44 \
         07 44 07 44 07 44 04 00 04 04 04 34 04 04 \
         5a a5",
    );
    let expected = write_packets(Command::SetLed, 0, &stream);
    assert_eq!(expected.len(), 10);
    assert_eq!(
        expected[0].bytes().as_slice(),
        unhex("13 04 0a 00 0e 00 03 03 01 00 00 04 04 07 01 15 20 02 00 7d").as_slice()
    );
    assert_eq!(
        expected[9].bytes().as_slice(),
        unhex("13 04 0a 09 02 5a a5 00 00 00 00 00 00 00 00 00 00 00 00 2b").as_slice()
    );

    // The device echoes each written packet back byte-identical; feeding
    // each sent packet back must advance the write to the next packet.
    let (mut state, effects) = write_step(
        WriteState::Idle,
        WriteEvent::Start {
            command: Command::SetLed,
            sub: 0,
            data: stream,
        },
    );
    assert_eq!(effects.len(), 1);
    let mut sent = effects[0];
    for (i, want) in expected.iter().enumerate() {
        match sent {
            WriteEffect::Send(p) => assert_eq!(&p, want, "packet {i}"),
        }
        let (next, effects) = write_step(state, WriteEvent::Reply(*want));
        state = next;
        if i + 1 < expected.len() {
            assert_eq!(effects.len(), 1, "packet {i}");
            sent = effects[0];
        } else {
            assert!(effects.is_empty());
        }
    }
    assert_eq!(state, WriteState::Done);
}
