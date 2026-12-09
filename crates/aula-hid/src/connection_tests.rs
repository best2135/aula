#![allow(clippy::unwrap_used)]

use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use aula_proto::{Command, Rgb, model_query, solid};

use super::*;

fn pipe_conn() -> (Connection, File) {
    let (read_fd, write_fd) = rustix::pipe::pipe().unwrap();
    let conn = Connection::from_file(File::from(read_fd));
    (conn, File::from(write_fd))
}

#[test]
fn recv_returns_a_valid_packet() {
    let (conn, mut writer) = pipe_conn();
    writer.write_all(model_query().bytes()).unwrap();
    let got = conn.recv(Duration::from_secs(1)).unwrap();
    assert_eq!(got, model_query());
}

#[test]
fn request_discards_replies_with_other_commands() {
    let (conn, mut writer) = pipe_conn();
    // An unrelated lighting packet first, then the model reply. No request
    // is sent: request() filtering is exercised through recv_before via a
    // pre-filled pipe, so run recv with a command filter by simulating the
    // reply order directly.
    let mut bytes = Vec::new();
    bytes.extend_from_slice(solid(Rgb::new(0xff, 0, 0)).bytes());
    bytes.extend_from_slice(model_query().bytes());
    writer.write_all(&bytes).unwrap();
    let deadline = Instant::now() + Duration::from_secs(1);
    let got = conn
        .recv_before(deadline, Some(Command::ModelId.byte()))
        .unwrap();
    assert_eq!(got, model_query());
}

#[test]
fn recv_times_out_on_silence() {
    let (conn, _writer) = pipe_conn();
    let err = conn.recv(Duration::from_millis(10)).unwrap_err();
    assert!(matches!(err, Error::Timeout), "got {err:?}");
}

#[test]
fn recv_rejects_a_bad_checksum() {
    let (conn, mut writer) = pipe_conn();
    let mut bytes = *model_query().bytes();
    bytes[PACKET_LEN - 1] = 0;
    writer.write_all(&bytes).unwrap();
    let err = conn.recv(Duration::from_secs(1)).unwrap_err();
    assert!(matches!(err, Error::Parse(_)), "got {err:?}");
}

#[test]
fn wired_open_is_unsupported() {
    let info = DeviceInfo {
        path: PathBuf::from("/dev/hidraw-wired"),
        vid: 0x258a,
        pid: 0x010c,
        transport: Transport::Wired,
        firmware: None,
    };
    let err = Connection::open(&info).unwrap_err();
    assert!(
        matches!(err, Error::UnsupportedTransport(Transport::Wired)),
        "got {err:?}"
    );
}
