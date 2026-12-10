#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::File;
use std::io;
use std::time::Duration;

use aula_proto::wired::{WiredCommand, WiredReport, direct_frame};
use aula_proto::{
    COLOR_TABLE_LEN, ColorTable, Frame, KeyAction, LED_BLOCK_LEN, Layer, LedBlock, MATRIX_ENTRIES,
    MATRIX_LEN, Model, Online, RGB_TABLE_LEN, Rgb, RgbTable,
};

use crate::connection::Connection;
use crate::device::Transport;

use super::*;

/// In-memory `FeatureIo`: records sent reports and sleeps, replays
/// queued replies, and fails sends from a queue first (an empty
/// queue means every later send succeeds).
struct MockFeatureIo {
    replies: RefCell<VecDeque<Result<WiredReport, Error>>>,
    send_results: RefCell<VecDeque<Result<(), Error>>>,
    sent: RefCell<Vec<WiredReport>>,
    sleeps: RefCell<Vec<Duration>>,
}

impl MockFeatureIo {
    fn new(replies: Vec<WiredReport>) -> Self {
        Self::with_results(replies.into_iter().map(Ok).collect(), Vec::new())
    }

    fn with_results(
        replies: Vec<Result<WiredReport, Error>>,
        send_results: Vec<Result<(), Error>>,
    ) -> Self {
        MockFeatureIo {
            replies: RefCell::new(replies.into_iter().collect()),
            send_results: RefCell::new(send_results.into_iter().collect()),
            sent: RefCell::new(Vec::new()),
            sleeps: RefCell::new(Vec::new()),
        }
    }

    fn sent(&self) -> Vec<WiredReport> {
        self.sent.borrow().clone()
    }

    fn headers(&self) -> Vec<[u8; 8]> {
        self.sent
            .borrow()
            .iter()
            .map(|report| {
                let mut header = [0u8; 8];
                header.copy_from_slice(&report.bytes()[..8]);
                header
            })
            .collect()
    }

    fn sent_payloads(&self) -> Vec<Vec<u8>> {
        self.sent
            .borrow()
            .iter()
            .map(|report| report.payload().to_vec())
            .collect()
    }

    fn sleeps(&self) -> Vec<Duration> {
        self.sleeps.borrow().clone()
    }
}

impl FeatureIo for MockFeatureIo {
    fn send_report(&self, report: &WiredReport) -> Result<(), Error> {
        self.sent.borrow_mut().push(*report);
        match self.send_results.borrow_mut().pop_front() {
            Some(result) => result,
            None => Ok(()),
        }
    }

    fn recv_report(&self) -> Result<WiredReport, Error> {
        match self.replies.borrow_mut().pop_front() {
            Some(reply) => reply,
            None => Err(Error::Timeout),
        }
    }

    fn sleep(&self, dur: Duration) {
        self.sleeps.borrow_mut().push(dur);
    }
}

fn io_error() -> Error {
    Error::Io(io::Error::new(
        io::ErrorKind::BrokenPipe,
        "mock send failure",
    ))
}

fn reply(cmd: WiredCommand, sub: u8, total: u8, index: u8, payload: &[u8]) -> WiredReport {
    let mut bytes = [0u8; 520];
    bytes[0] = 0x06;
    bytes[1] = cmd.byte();
    bytes[2] = sub;
    bytes[4] = total;
    bytes[5] = index;
    bytes[6..8].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    bytes[8..8 + payload.len()].copy_from_slice(payload);
    WiredReport::from_bytes(&bytes).unwrap()
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

fn sample_led_block() -> LedBlock {
    let mut raw = [0u8; LED_BLOCK_LEN];
    raw[0x0a] = 1;
    raw[126] = 0x5a;
    raw[127] = 0xa5;
    LedBlock::parse(&raw).unwrap()
}

fn sample_keymap() -> Keymap {
    let mut keymap = Keymap::parse(&vec![0u8; MATRIX_LEN]).unwrap();
    assert!(keymap.set(0, KeyAction::keyboard(4)));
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
fn wired_timing_constants_match_the_protocol_doc() {
    assert_eq!(WIRED_CHUNK_DELAY, Duration::from_millis(20));
    assert_eq!(WIRED_RETRY_DELAY, Duration::from_millis(70));
    assert_eq!(WIRED_RETRIES, 3);
    assert_eq!(WIRED_READ_WAIT, Duration::from_millis(20));
}

#[test]
fn read_model_uses_confirmed_psd_bytes() {
    // research/f75-wired-readback.md: Psd reply payload, model 0xCD.
    let mock = MockFeatureIo::new(vec![reply(
        WiredCommand::GetPsd,
        1,
        1,
        0,
        &[0x03, 0x00, 0x00, 0x00, 0x00, 0xcd],
    )]);
    assert_eq!(read_model_with(&mock).unwrap(), Model::F75);
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x82, 0x01, 0x00, 0x01, 0x00, 0x06, 0x00]]
    );
    assert_eq!(mock.sleeps(), vec![WIRED_READ_WAIT]);

    let mock = MockFeatureIo::new(vec![reply(
        WiredCommand::GetPsd,
        1,
        1,
        0,
        &[0x03, 0x00, 0x00, 0x00, 0x00, 0xa4],
    )]);
    assert_eq!(read_model_with(&mock).unwrap(), Model::F99);
}

#[test]
fn read_led_block_uses_confirmed_bytes() {
    // The 128-byte LED block from research/f75-wired-readback.md.
    let payload: [u8; LED_BLOCK_LEN] = [
        0x00, 0x03, 0x03, 0x02, 0x00, 0x00, 0x04, 0x04, 0x07, 0x00, 0x0f, 0x20, 0x01, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x01, 0x00, 0x02, 0x01, 0x00, 0xff, 0x02, 0x00, 0x01, 0x00, 0x01, 0x00,
        0x03, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x09, 0x35,
        0x04, 0x37, 0x05, 0x37, 0x08, 0x37, 0x09, 0x37, 0x00, 0x37, 0x08, 0x37, 0x09, 0x37, 0x09,
        0x37, 0x09, 0x37, 0x08, 0x35, 0x06, 0x37, 0x09, 0x37, 0x09, 0x37, 0x09, 0x37, 0x02, 0x37,
        0x04, 0x37, 0x09, 0x37, 0x09, 0x37, 0x09, 0x37, 0x07, 0x47, 0x07, 0x47, 0x07, 0x44, 0x07,
        0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x04, 0x09, 0x04, 0x04,
        0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x5a, 0xa5,
    ];
    let mock = MockFeatureIo::new(vec![reply(WiredCommand::GetLed, 0, 1, 0, &payload)]);
    let got = read_led_block_with(&mock).unwrap();
    assert_eq!(got, LedBlock::parse(&payload).unwrap());
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x84, 0x00, 0x00, 0x01, 0x00, 0x80, 0x00]]
    );
}

#[test]
fn read_keymap_fn_uses_confirmed_header() {
    // Confirmed in the readback: GetMatrix sub 1 requesting 504 bytes.
    let raw = pattern(MATRIX_LEN);
    let mock = MockFeatureIo::new(vec![reply(WiredCommand::GetMatrix, 1, 1, 0, &raw)]);
    let got = read_keymap_with(&mock, Layer::Fn).unwrap();
    assert_eq!(got, Keymap::parse(&raw).unwrap());
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x83, 0x01, 0x00, 0x01, 0x00, 0xf8, 0x01]]
    );
}

#[test]
fn read_color_table_uses_get_game() {
    // Wired 0x86 is GetGame (per-key colors), sub = group.
    let raw = pattern(COLOR_TABLE_LEN);
    let mock = MockFeatureIo::new(vec![reply(WiredCommand::GetGame, 2, 1, 0, &raw)]);
    let got = read_color_table_with(&mock, 2).unwrap();
    assert_eq!(got, ColorTable::parse(&raw).unwrap());
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x86, 0x02, 0x00, 0x01, 0x00, 0x7a, 0x01]]
    );
}

#[test]
fn read_rgb_table_uses_confirmed_header() {
    let raw = pattern(RGB_TABLE_LEN);
    let mock = MockFeatureIo::new(vec![reply(WiredCommand::GetRgbTable, 0, 1, 0, &raw)]);
    let got = read_rgb_table_with(&mock).unwrap();
    assert_eq!(got, RgbTable::parse(&raw).unwrap());
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x8a, 0x00, 0x00, 0x01, 0x00, 0xea, 0x01]]
    );
}

#[test]
fn read_pages_concatenates_pages_in_order() {
    let mock = MockFeatureIo::new(vec![
        reply(WiredCommand::GetMatrix, 0, 3, 0, b"aa"),
        reply(WiredCommand::GetMatrix, 0, 3, 1, b"bb"),
        reply(WiredCommand::GetMatrix, 0, 3, 2, b"cc"),
    ]);
    let got = wired_read_pages_with(&mock, WiredCommand::GetMatrix, 0, 3, 2).unwrap();
    assert_eq!(got, b"aabbcc");
    assert_eq!(
        mock.headers(),
        vec![
            [0x06, 0x83, 0x00, 0x00, 0x03, 0x00, 0x02, 0x00],
            [0x06, 0x83, 0x00, 0x00, 0x03, 0x01, 0x02, 0x00],
            [0x06, 0x83, 0x00, 0x00, 0x03, 0x02, 0x02, 0x00],
        ]
    );
    assert_eq!(mock.sleeps(), vec![WIRED_READ_WAIT; 3]);
}

#[test]
fn read_pages_truncates_reply_payload_to_chunk_len() {
    let mock = MockFeatureIo::new(vec![reply(
        WiredCommand::GetLed,
        0,
        1,
        0,
        &[1, 2, 3, 4, 5, 6, 7, 8],
    )]);
    let got = wired_read_pages_with(&mock, WiredCommand::GetLed, 0, 1, 4).unwrap();
    assert_eq!(got, vec![1, 2, 3, 4]);
}

#[test]
fn read_pages_rejects_zero_pages_and_oversize_chunks() {
    let mock = MockFeatureIo::new(Vec::new());
    let err = wired_read_pages_with(&mock, WiredCommand::GetLed, 0, 0, 4).unwrap_err();
    assert!(matches!(err, Error::Protocol(_)), "got {err:?}");
    let err = wired_read_pages_with(&mock, WiredCommand::GetLed, 0, 1, 513).unwrap_err();
    assert!(matches!(err, Error::Protocol(_)), "got {err:?}");
    assert!(mock.sent().is_empty());
}

#[test]
fn read_macro_buffer_reads_eight_confirmed_pages() {
    // Header table in research/f75-wired-readback.md, pages 0..8.
    let replies: Vec<WiredReport> = (0..8u8)
        .map(|page| reply(WiredCommand::GetMacro, 0, 8, page, &vec![page; 512]))
        .collect();
    let mock = MockFeatureIo::new(replies);
    let got = read_macro_buffer_with(&mock).unwrap();
    assert_eq!(got.len(), 4096);
    for page in 0..8usize {
        assert_eq!(&got[page * 512..(page + 1) * 512], &vec![page as u8; 512]);
    }
    let expected_headers: Vec<[u8; 8]> = (0..8u8)
        .map(|page| [0x06, 0x85, 0x00, 0x00, 0x08, page, 0x00, 0x02])
        .collect();
    assert_eq!(mock.headers(), expected_headers);
    assert_eq!(mock.sleeps(), vec![WIRED_READ_WAIT; 8]);
}

#[test]
fn read_macro_block_reads_one_named_page() {
    let payload = pattern(512);
    let mock = MockFeatureIo::new(vec![reply(WiredCommand::GetMacro, 0, 8, 3, &payload)]);
    let got = read_macro_block_with(&mock, 3).unwrap();
    assert_eq!(got, payload);
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x85, 0x00, 0x00, 0x08, 0x03, 0x00, 0x02]]
    );
}

#[test]
fn read_macro_block_rejects_index_past_the_buffer() {
    let mock = MockFeatureIo::new(Vec::new());
    let err = read_macro_block_with(&mock, 8).unwrap_err();
    assert!(
        matches!(err, Error::Protocol(ref msg) if msg.contains("out of range")),
        "got {err:?}"
    );
    assert!(mock.sent().is_empty());
}

#[test]
fn write_led_block_sends_one_page_after_the_chunk_delay() {
    let block = sample_led_block();
    let mock = MockFeatureIo::new(Vec::new());
    write_led_block_with(&mock, &block).unwrap();
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x04, 0x00, 0x00, 0x01, 0x00, 0x80, 0x00]]
    );
    assert_eq!(mock.sent_payloads(), vec![block.encode().to_vec()]);
    assert_eq!(mock.sleeps(), vec![WIRED_CHUNK_DELAY]);
}

#[test]
fn write_keymap_color_and_rgb_tables_use_wired_commands() {
    let keymap = sample_keymap();
    let mock = MockFeatureIo::new(Vec::new());
    write_keymap_with(&mock, Layer::Fn, &keymap).unwrap();
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x03, 0x01, 0x00, 0x01, 0x00, 0xf8, 0x01]]
    );
    assert_eq!(mock.sent_payloads(), vec![keymap.encode().to_vec()]);

    // Wired 0x06 is SetGame (per-key colors), never a reset.
    let colors = sample_color_table();
    let mock = MockFeatureIo::new(Vec::new());
    write_color_table_with(&mock, 3, &colors).unwrap();
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x06, 0x03, 0x00, 0x01, 0x00, 0x7a, 0x01]]
    );
    assert_eq!(mock.sent_payloads(), vec![colors.encode().to_vec()]);

    let table = sample_rgb_table();
    let mock = MockFeatureIo::new(Vec::new());
    write_rgb_table_with(&mock, &table).unwrap();
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x0a, 0x00, 0x00, 0x01, 0x00, 0xea, 0x01]]
    );
    assert_eq!(mock.sent_payloads(), vec![table.encode().to_vec()]);
}

#[test]
fn write_macro_buffer_chunks_into_pages() {
    let buffer = pattern(1025);
    let mock = MockFeatureIo::new(Vec::new());
    write_macro_buffer_with(&mock, &buffer).unwrap();
    assert_eq!(
        mock.headers(),
        vec![
            [0x06, 0x05, 0x00, 0x00, 0x03, 0x00, 0x00, 0x02],
            [0x06, 0x05, 0x00, 0x00, 0x03, 0x01, 0x00, 0x02],
            [0x06, 0x05, 0x00, 0x00, 0x03, 0x02, 0x01, 0x00],
        ]
    );
    let payloads = mock.sent_payloads();
    assert_eq!(payloads.concat(), buffer);
    assert_eq!(mock.sleeps(), vec![WIRED_CHUNK_DELAY; 3]);
}

#[test]
fn write_macro_buffer_rejects_oversize_before_sending() {
    let mock = MockFeatureIo::new(Vec::new());
    let err = write_macro_buffer_with(&mock, &vec![0u8; 4097]).unwrap_err();
    assert!(
        matches!(err, Error::Protocol(ref msg) if msg.contains("too large")),
        "got {err:?}"
    );
    assert!(mock.sent().is_empty());
    assert!(mock.sleeps().is_empty());
}

#[test]
fn send_retries_on_io_error_and_recovers() {
    let mock = MockFeatureIo::with_results(
        vec![Ok(reply(
            WiredCommand::GetPsd,
            1,
            1,
            0,
            &[0x03, 0x00, 0x00, 0x00, 0x00, 0xcd],
        ))],
        vec![Err(io_error()), Err(io_error())],
    );
    assert_eq!(read_model_with(&mock).unwrap(), Model::F75);
    // Two failed sends, then the successful third send.
    assert_eq!(mock.sent().len(), 3);
    assert!(mock.sent().iter().all(|r| *r == mock.sent()[0]));
    assert_eq!(
        mock.sleeps(),
        vec![WIRED_RETRY_DELAY, WIRED_RETRY_DELAY, WIRED_READ_WAIT]
    );
}

#[test]
fn send_retry_exhaustion_returns_the_io_error() {
    let mock = MockFeatureIo::with_results(
        Vec::new(),
        vec![Err(io_error()), Err(io_error()), Err(io_error())],
    );
    let err = read_led_block_with(&mock).unwrap_err();
    assert!(matches!(err, Error::Io(_)), "got {err:?}");
    assert_eq!(mock.sent().len(), WIRED_RETRIES);
    // No retry delay after the final attempt, and no read wait.
    assert_eq!(mock.sleeps(), vec![WIRED_RETRY_DELAY; 2]);
}

#[test]
fn write_also_retries_on_io_error() {
    let block = sample_led_block();
    let mock = MockFeatureIo::with_results(Vec::new(), vec![Err(io_error())]);
    write_led_block_with(&mock, &block).unwrap();
    assert_eq!(mock.sent().len(), 2);
    assert_eq!(mock.sleeps(), vec![WIRED_CHUNK_DELAY, WIRED_RETRY_DELAY]);
}

#[test]
fn non_io_send_error_is_not_retried() {
    let mock =
        MockFeatureIo::with_results(Vec::new(), vec![Err(Error::Protocol("nope".to_string()))]);
    let err = read_model_with(&mock).unwrap_err();
    assert!(matches!(err, Error::Protocol(_)), "got {err:?}");
    assert_eq!(mock.sent().len(), 1);
    assert!(mock.sleeps().is_empty());
}

#[test]
fn recv_error_propagates_after_the_read_wait() {
    let mock = MockFeatureIo::new(Vec::new());
    let err = read_model_with(&mock).unwrap_err();
    assert!(matches!(err, Error::Timeout), "got {err:?}");
    assert_eq!(mock.sent().len(), 1);
    assert_eq!(mock.sleeps(), vec![WIRED_READ_WAIT]);
}

#[test]
fn direct_frame_maps_frame_into_the_first_matrix_slots() {
    let mut frame = Frame::new();
    frame.set(0, Rgb::new(255, 0, 0));
    frame.set(35, Rgb::new(0, 255, 0));
    frame.set(125, Rgb::new(0, 0, 255));
    // Past the matrix slots: not part of a wired direct frame.
    frame.set(200, Rgb::new(9, 9, 9));

    let mut leds = [Rgb::default(); MATRIX_ENTRIES];
    leds[0] = Rgb::new(255, 0, 0);
    leds[35] = Rgb::new(0, 255, 0);
    leds[125] = Rgb::new(0, 0, 255);

    let mock = MockFeatureIo::new(Vec::new());
    send_direct_frame_with(&mock, &frame).unwrap();
    assert_eq!(mock.sent(), vec![direct_frame(&leds)]);
    assert_eq!(
        mock.headers(),
        vec![[0x06, 0x08, 0x00, 0x00, 0x01, 0x00, 0x7a, 0x01]]
    );
    assert!(mock.sleeps().is_empty());
}

#[test]
fn direct_frame_retries_on_io_error() {
    let mut frame = Frame::new();
    frame.set(1, Rgb::new(1, 2, 3));
    let mock = MockFeatureIo::with_results(Vec::new(), vec![Err(io_error())]);
    send_direct_frame_with(&mock, &frame).unwrap();
    assert_eq!(mock.sent().len(), 2);
    assert_eq!(mock.sleeps(), vec![WIRED_RETRY_DELAY]);
}

fn pipe_connection(transport: Transport) -> (Connection, File) {
    let (read_fd, write_fd) = rustix::pipe::pipe().unwrap();
    let conn = Connection::from_file_with_transport(File::from(read_fd), transport);
    (conn, File::from(write_fd))
}

#[test]
fn wired_connection_read_online_is_awake_without_io() {
    let (conn, _writer) = pipe_connection(Transport::Wired);
    assert_eq!(conn.read_online().unwrap(), Online::Awake);
}

#[test]
fn wired_connection_read_status_is_unsupported() {
    let (conn, _writer) = pipe_connection(Transport::Wired);
    let err = conn.read_status().unwrap_err();
    assert!(
        matches!(err, Error::UnsupportedTransport(Transport::Wired)),
        "got {err:?}"
    );
}

#[test]
fn dongle_connection_send_direct_frame_is_unsupported() {
    let (conn, _writer) = pipe_connection(Transport::Dongle);
    let err = conn.send_direct_frame(&Frame::new()).unwrap_err();
    assert!(
        matches!(err, Error::UnsupportedTransport(Transport::Dongle)),
        "got {err:?}"
    );
}

#[test]
fn wired_connection_dispatches_typed_reads_to_feature_reports() {
    // A pipe cannot answer HIDIOCSFEATURE, so the wired path fails
    // with an I/O error instead of UnsupportedTransport.
    let (conn, _writer) = pipe_connection(Transport::Wired);
    let err = conn.read_model().unwrap_err();
    assert!(matches!(err, Error::Io(_)), "got {err:?}");
}

#[test]
fn wired_connection_dispatches_direct_frame_to_feature_reports() {
    let (conn, _writer) = pipe_connection(Transport::Wired);
    let mut frame = Frame::new();
    frame.set(0, Rgb::new(1, 2, 3));
    let err = conn.send_direct_frame(&frame).unwrap_err();
    assert!(matches!(err, Error::Io(_)), "got {err:?}");
}

#[test]
fn wired_connection_write_macro_buffer_rejects_oversize_before_io() {
    let (conn, _writer) = pipe_connection(Transport::Wired);
    let err = conn.write_macro_buffer(&vec![0u8; 4097]).unwrap_err();
    assert!(
        matches!(err, Error::Protocol(ref msg) if msg.contains("too large")),
        "got {err:?}"
    );
}
