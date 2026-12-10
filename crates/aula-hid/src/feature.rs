#![allow(unsafe_code)]
//! HID feature-report ioctls for the wired transport.
//!
//! The only `unsafe` in this crate lives here: the kernel HID ABI
//! takes a pointer to a 520-byte buffer and reads or fills exactly
//! that many bytes for `HIDIOCSFEATURE(520)` / `HIDIOCGFEATURE(520)`.
//! rustix 1.1 exposes `ioctl` unconditionally (there is no Cargo
//! feature to enable for it), so no feature flag is needed.

use std::fs::File;
use std::io;

use aula_proto::wired::REPORT_LEN;
use rustix::ioctl::{Opcode, Updater, ioctl, opcode};

/// `HIDIOCSFEATURE(520)`: `_IOWR('H', 0x06, [u8; 520])`.
const HIDIOCSFEATURE_REPORT: Opcode = opcode::read_write::<[u8; REPORT_LEN]>(b'H', 0x06);
/// `HIDIOCGFEATURE(520)`: `_IOWR('H', 0x07, [u8; 520])`.
const HIDIOCGFEATURE_REPORT: Opcode = opcode::read_write::<[u8; REPORT_LEN]>(b'H', 0x07);

/// Sends one 520-byte feature report with `HIDIOCSFEATURE(520)`.
pub(crate) fn send_feature_report(file: &File, report: &[u8; REPORT_LEN]) -> io::Result<()> {
    let mut buf = *report;
    // SAFETY: `HIDIOCSFEATURE` reads exactly `REPORT_LEN` bytes from
    // the buffer the kernel is handed; `buf` is a live, aligned
    // `[u8; REPORT_LEN]` that outlives the call, and opcode 0x06
    // with size 520 matches the kernel HID ABI for this report.
    let updater = unsafe { Updater::<HIDIOCSFEATURE_REPORT, _>::new(&mut buf) };
    // SAFETY: same kernel ABI guarantee as above; the updater hands
    // the kernel a pointer to `buf`, which stays alive and
    // unborrowed elsewhere for the duration of the ioctl.
    unsafe { ioctl(file, updater) }?;
    Ok(())
}

/// Receives one 520-byte feature report with `HIDIOCGFEATURE(520)`.
pub(crate) fn recv_feature_report(file: &File, report_id: u8) -> io::Result<[u8; REPORT_LEN]> {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = report_id;
    // SAFETY: `HIDIOCGFEATURE` writes exactly `REPORT_LEN` bytes
    // into the buffer the kernel is handed; `buf` is a live,
    // aligned `[u8; REPORT_LEN]` that outlives the call, and
    // opcode 0x07 with size 520 matches the kernel HID ABI.
    let updater = unsafe { Updater::<HIDIOCGFEATURE_REPORT, _>::new(&mut buf) };
    // SAFETY: same kernel ABI guarantee as above; the updater hands
    // the kernel a pointer to `buf`, which stays alive and
    // unborrowed elsewhere for the duration of the ioctl.
    unsafe { ioctl(file, updater) }?;
    Ok(buf)
}
