#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Duration;

use aula_proto::{
    COLOR_TABLE_LEN, ColorTable, Command, KeyAction, Keymap, LED_BLOCK_LEN, LED_FN, Layer,
    MACRO_BLOCK_SIZE, MACRO_BUFFER_SIZE, MACRO_READ_CMD, MACRO_WRITE_CMD, MATRIX_LEN, Model,
    Online, PAYLOAD_LEN, Packet, RGB_TABLE_LEN, Rgb, RgbTable, Status, TransferError, get_request,
    model_query, packet_count, write_packets,
};

use super::*;

const PKT_TIMEOUT: Duration = Duration::from_millis(10);
const OVERALL_TIMEOUT: Duration = Duration::from_secs(5);

/// In-memory `PacketIo`: records every sent packet and replays the
/// queued replies in order; an empty queue reads as a timeout.
struct MockIo {
    replies: RefCell<VecDeque<Result<Packet, Error>>>,
    sent: RefCell<Vec<Packet>>,
}

impl MockIo {
    fn new(replies: Vec<Packet>) -> Self {
        Self::with_results(replies.into_iter().map(Ok).collect())
    }

    fn with_results(replies: Vec<Result<Packet, Error>>) -> Self {
        MockIo {
            replies: RefCell::new(replies.into_iter().collect()),
            sent: RefCell::new(Vec::new()),
        }
    }

    fn sent(&self) -> Vec<Packet> {
        self.sent.borrow().clone()
    }
}

impl PacketIo for MockIo {
    fn send_packet(&self, packet: &Packet) -> Result<(), Error> {
        self.sent.borrow_mut().push(*packet);
        Ok(())
    }

    fn recv_packet(&self, _timeout: Duration) -> Result<Packet, Error> {
        match self.replies.borrow_mut().pop_front() {
            Some(reply) => reply,
            None => Err(Error::Timeout),
        }
    }
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

/// Splits `data` into device-style reply packets for `command`.
fn reply_packets(command: Command, data: &[u8]) -> Vec<Packet> {
    let total = u8::try_from(packet_count(data.len())).unwrap();
    data.chunks(PAYLOAD_LEN)
        .enumerate()
        .map(|(i, chunk)| {
            let len = u8::try_from(chunk.len()).unwrap();
            Packet::new(command, total, u8::try_from(i).unwrap(), len, chunk)
        })
        .collect()
}

fn ack(command: Command, index: u8) -> Packet {
    Packet::new(command, 1, index, 0, &[])
}

fn acks(command: Command, packets: usize) -> Vec<Packet> {
    (0..packets)
        .map(|i| ack(command, u8::try_from(i).unwrap()))
        .collect()
}

fn sample_led_block() -> aula_proto::LedBlock {
    let mut raw = [0u8; LED_BLOCK_LEN];
    raw[0x0a] = 1;
    raw[126] = 0x5a;
    raw[127] = 0xa5;
    aula_proto::LedBlock::parse(&raw).unwrap()
}

fn sample_keymap() -> Keymap {
    let mut keymap = Keymap::parse(&vec![0u8; MATRIX_LEN]).unwrap();
    assert!(keymap.set(0, KeyAction::keyboard(4)));
    assert!(keymap.set(LED_FN, KeyAction::Fn));
    keymap
}

fn sample_color_table() -> ColorTable {
    let mut table = ColorTable::parse(&vec![0u8; COLOR_TABLE_LEN]).unwrap();
    assert!(table.set(0, Rgb::new(10, 20, 30)));
    assert!(table.set(125, Rgb::new(1, 2, 3)));
    table
}

fn sample_rgb_table() -> RgbTable {
    let mut table = RgbTable::parse(&vec![0u8; RGB_TABLE_LEN]).unwrap();
    table.palettes[0][0] = Rgb::new(9, 8, 7);
    table.trailer[0] = 0xff;
    table
}

#[test]
fn read_reassembles_multi_packet_block() {
    let data = pattern(30);
    let mock = MockIo::new(reply_packets(Command::GetLed, &data));
    let got = read_block_with(&mock, Command::GetLed, 0, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(got, data);
    assert_eq!(mock.sent(), vec![get_request(Command::GetLed, 0)]);
}

#[test]
fn read_ignores_stray_packets() {
    let data = pattern(30);
    let mut replies = reply_packets(Command::GetMatrix, &pattern(14));
    let mut real = reply_packets(Command::GetLed, &data);
    replies.push(real.remove(0));
    // A stray from another command between the real packets.
    replies.push(ack(Command::Event, 0));
    replies.extend(real);
    let mock = MockIo::new(replies);
    let got = read_block_with(&mock, Command::GetLed, 0, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(got, data);
    assert_eq!(mock.sent().len(), 1);
}

#[test]
fn read_retries_after_timeout_and_recovers() {
    let data = pattern(30);
    let mut results = vec![Err(Error::Timeout)];
    results.extend(reply_packets(Command::GetLed, &data).into_iter().map(Ok));
    let mock = MockIo::with_results(results);
    let got = read_block_with(&mock, Command::GetLed, 0, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(got, data);
    // The timed-out attempt sent one request; the retry sent another.
    assert_eq!(
        mock.sent(),
        vec![
            get_request(Command::GetLed, 0),
            get_request(Command::GetLed, 0)
        ]
    );
}

#[test]
fn read_fails_with_transfer_after_retry_exhaustion() {
    let mock = MockIo::new(Vec::new());
    let err = read_block_with(&mock, Command::GetLed, 0, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap_err();
    assert!(
        matches!(
            err,
            Error::Transfer(TransferError::ReadFailed {
                command: 0x44,
                sub: 0
            })
        ),
        "got {err:?}"
    );
    assert_eq!(mock.sent().len(), 3);
}

#[test]
fn write_follows_ack_sequence() {
    let data = pattern(28);
    let mock = MockIo::new(acks(Command::SetLed, 2));
    write_block_with(
        &mock,
        Command::SetLed,
        0,
        &data,
        PKT_TIMEOUT,
        OVERALL_TIMEOUT,
    )
    .unwrap();
    assert_eq!(mock.sent(), write_packets(Command::SetLed, 0, &data));
}

#[test]
fn write_retries_after_wrong_ack_and_recovers() {
    let data = pattern(28);
    // Ack for packet 1 first (wrong while packet 0 is in flight),
    // then the correct acks.
    let mock = MockIo::new(vec![
        ack(Command::SetLed, 1),
        ack(Command::SetLed, 0),
        ack(Command::SetLed, 1),
    ]);
    write_block_with(
        &mock,
        Command::SetLed,
        0,
        &data,
        PKT_TIMEOUT,
        OVERALL_TIMEOUT,
    )
    .unwrap();
    let packets = write_packets(Command::SetLed, 0, &data);
    assert_eq!(mock.sent(), vec![packets[0], packets[0], packets[1]]);
}

#[test]
fn write_fails_with_transfer_after_retry_exhaustion() {
    let mock = MockIo::new(Vec::new());
    let err = write_block_with(
        &mock,
        Command::SetLed,
        0,
        &pattern(14),
        PKT_TIMEOUT,
        OVERALL_TIMEOUT,
    )
    .unwrap_err();
    assert!(
        matches!(
            err,
            Error::Transfer(TransferError::WriteFailed {
                command: 0x04,
                index: 0
            })
        ),
        "got {err:?}"
    );
    // Five tries of the same packet, then failure.
    assert_eq!(mock.sent().len(), 5);
    assert!(mock.sent().iter().all(|p| *p == mock.sent()[0]));
}

#[test]
fn write_macro_buffer_sends_two_blocks() {
    let buffer = pattern(1024);
    let per_block = packet_count(MACRO_BLOCK_SIZE);
    let mut replies = acks(Command::from_byte(MACRO_WRITE_CMD), per_block);
    replies.extend(acks(Command::from_byte(MACRO_WRITE_CMD), per_block));
    let mock = MockIo::new(replies);
    write_macro_buffer_with(&mock, &buffer, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    let sent = mock.sent();
    assert_eq!(sent.len(), 2 * per_block);
    assert_eq!(sent[0].command().byte(), MACRO_WRITE_CMD);
    assert_eq!(sent[0].byte4() >> 4, 0);
    assert_eq!(sent[per_block].byte4() >> 4, 1);
    assert_eq!(&sent[0].payload()[..], &buffer[..PAYLOAD_LEN]);
    assert_eq!(
        &sent[per_block].payload()[..],
        &buffer[MACRO_BLOCK_SIZE..MACRO_BLOCK_SIZE + PAYLOAD_LEN]
    );
    // 512 = 36 full packets plus an 8-byte tail in each block.
    assert_eq!(sent[per_block - 1].byte4() & 0x0f, 8);
}

#[test]
fn write_macro_buffer_rejects_oversize_before_sending() {
    let buffer = vec![0u8; MACRO_BUFFER_SIZE + 1];
    let mock = MockIo::new(Vec::new());
    let err = write_macro_buffer_with(&mock, &buffer, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap_err();
    assert!(
        matches!(err, Error::Protocol(ref msg) if msg.contains("too large")),
        "got {err:?}"
    );
    assert!(mock.sent().is_empty());
}

#[test]
fn read_led_block_typed() {
    let block = sample_led_block();
    let mock = MockIo::new(reply_packets(Command::GetLed, &block.encode()));
    let got = read_led_block_with(&mock, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(got, block);
    assert_eq!(mock.sent(), vec![get_request(Command::GetLed, 0)]);
}

#[test]
fn read_keymap_typed() {
    let keymap = sample_keymap();
    let mock = MockIo::new(reply_packets(Command::GetMatrix, &keymap.encode()));
    let got = read_keymap_with(&mock, Layer::Fn, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(got, keymap);
    assert_eq!(
        mock.sent(),
        vec![get_request(Command::GetMatrix, Layer::Fn.sub())]
    );
}

#[test]
fn read_color_table_typed() {
    let table = sample_color_table();
    let mock = MockIo::new(reply_packets(Command::GetColors, &table.encode()));
    let got = read_color_table_with(&mock, 2, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(got, table);
    assert_eq!(mock.sent(), vec![get_request(Command::GetColors, 2)]);
}

#[test]
fn read_rgb_table_typed() {
    let table = sample_rgb_table();
    let mock = MockIo::new(reply_packets(Command::GetRgbTable, &table.encode()));
    let got = read_rgb_table_with(&mock, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(got, table);
    assert_eq!(mock.sent(), vec![get_request(Command::GetRgbTable, 0)]);
}

#[test]
fn read_model_typed_discards_strays() {
    // Captured F75 shape: 10 payload bytes, model byte at packet byte 10.
    let reply = Packet::new(
        Command::ModelId,
        1,
        0,
        10,
        &[3, 0, 0, 0, 0, 0xcd, 1, 0, 0, 0],
    );
    let mock = MockIo::new(vec![ack(Command::Event, 0), reply]);
    let got = read_model_with(&mock, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(got, Model::F75);
    assert_eq!(mock.sent(), vec![model_query()]);
}

#[test]
fn read_status_typed() {
    let mock = MockIo::new(reply_packets(Command::GetStatus, &[85, 1]));
    let got = read_status_with(&mock, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(
        got,
        Status {
            battery_percent: 85,
            second: 1
        }
    );
    assert_eq!(mock.sent(), vec![get_request(Command::GetStatus, 0)]);
}

#[test]
fn read_online_typed() {
    let mock = MockIo::new(reply_packets(Command::Online, &[1]));
    let got = read_online_with(&mock, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(got, Online::Awake);
}

#[test]
fn read_macro_block_typed() {
    let data = pattern(20);
    let mock = MockIo::new(reply_packets(Command::from_byte(MACRO_READ_CMD), &data));
    let got = read_macro_block_with(&mock, 2, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(got, data);
    let sent = mock.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].command().byte(), MACRO_READ_CMD);
    assert_eq!(sent[0].byte4() >> 4, 2);
}

#[test]
fn protocol_decode_failure_is_protocol_error() {
    // A 128-byte LED block with a bad footer decodes as packets fine
    // but fails the typed parse.
    let mock = MockIo::new(reply_packets(Command::GetLed, &[0u8; LED_BLOCK_LEN]));
    let err = read_led_block_with(&mock, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap_err();
    assert!(
        matches!(err, Error::Protocol(ref msg) if msg.contains("LED")),
        "got {err:?}"
    );
    // A battery byte over 100 is likewise a protocol failure.
    let mock = MockIo::new(reply_packets(Command::GetStatus, &[101, 1]));
    let err = read_status_with(&mock, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap_err();
    assert!(
        matches!(err, Error::Protocol(ref msg) if msg.contains("status")),
        "got {err:?}"
    );
}

#[test]
fn write_led_block_and_keymap_typed() {
    let block = sample_led_block();
    let led_packets = packet_count(block.encode().len());
    let mock = MockIo::new(acks(Command::SetLed, led_packets));
    write_led_block_with(&mock, &block, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(
        mock.sent(),
        write_packets(Command::SetLed, 0, &block.encode())
    );

    let keymap = sample_keymap();
    let keymap_packets = packet_count(keymap.encode().len());
    let mock = MockIo::new(acks(Command::SetMatrix, keymap_packets));
    write_keymap_with(&mock, Layer::Fn, &keymap, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(
        mock.sent(),
        write_packets(Command::SetMatrix, Layer::Fn.sub(), &keymap.encode())
    );
}

#[test]
fn write_color_and_rgb_tables_typed() {
    let colors = sample_color_table();
    let packets = packet_count(colors.encode().len());
    let mock = MockIo::new(acks(Command::SetColors, packets));
    write_color_table_with(&mock, 3, &colors, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(
        mock.sent(),
        write_packets(Command::SetColors, 3, &colors.encode())
    );

    let table = sample_rgb_table();
    let packets = packet_count(table.encode().len());
    let mock = MockIo::new(acks(Command::SetRgbTable, packets));
    write_rgb_table_with(&mock, &table, PKT_TIMEOUT, OVERALL_TIMEOUT).unwrap();
    assert_eq!(
        mock.sent(),
        write_packets(Command::SetRgbTable, 0, &table.encode())
    );
}
