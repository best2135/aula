use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

use aula_proto::wired::REPORT_ID as WIRED_REPORT_ID;
use aula_proto::wired::WiredReport;
use aula_proto::{PACKET_LEN, Packet, REPORT_ID};
use rustix::event::{PollFd, PollFlags, Timespec, poll};

use crate::device::{DeviceInfo, Transport};
use crate::error::Error;

/// A connection to one keyboard's vendor hidraw node.
///
/// The dongle transport carries 20-byte packet I/O ([`Connection::send`],
/// [`Connection::recv`], [`Connection::request`]); the wired transport
/// carries 520-byte feature reports ([`Connection::send_wired_report`],
/// [`Connection::recv_wired_report`]). Calling a method for the other
/// transport returns [`Error::UnsupportedTransport`].
#[derive(Debug)]
pub struct Connection {
    file: File,
    info: DeviceInfo,
}

impl Connection {
    pub fn open(info: &DeviceInfo) -> Result<Self, Error> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&info.path)
            .map_err(|err| Error::from_io_at(err, &info.path))?;
        Ok(Connection {
            file,
            info: info.clone(),
        })
    }

    pub fn info(&self) -> &DeviceInfo {
        &self.info
    }

    /// Writes one packet to the device. Dongle transport only.
    pub fn send(&self, packet: &Packet) -> Result<(), Error> {
        if self.info.transport != Transport::Dongle {
            return Err(Error::UnsupportedTransport(self.info.transport));
        }
        (&self.file)
            .write_all(packet.bytes())
            .map_err(|err| Error::from_io_at(err, &self.info.path))
    }

    /// Reads the next valid packet, discarding unrelated input reports
    /// (other report IDs, other lengths) until `timeout` elapses.
    pub fn recv(&self, timeout: Duration) -> Result<Packet, Error> {
        if self.info.transport != Transport::Dongle {
            return Err(Error::UnsupportedTransport(self.info.transport));
        }
        let deadline = Instant::now() + timeout;
        self.recv_before(deadline, None)
    }

    /// Sends `packet` and returns the first reply whose command byte
    /// matches the request's, discarding anything else, within `timeout`.
    pub fn request(&self, packet: &Packet, timeout: Duration) -> Result<Packet, Error> {
        if self.info.transport != Transport::Dongle {
            return Err(Error::UnsupportedTransport(self.info.transport));
        }
        self.send(packet)?;
        let deadline = Instant::now() + timeout;
        self.recv_before(deadline, Some(packet.command().byte()))
    }

    /// Sends one 520-byte feature report. Wired transport only.
    pub fn send_wired_report(&self, report: &WiredReport) -> Result<(), Error> {
        if self.info.transport != Transport::Wired {
            return Err(Error::UnsupportedTransport(self.info.transport));
        }
        crate::feature::send_feature_report(&self.file, report.bytes())
            .map_err(|err| Error::from_io_at(err, &self.info.path))
    }

    /// Receives one 520-byte feature report. Wired transport only.
    pub fn recv_wired_report(&self) -> Result<WiredReport, Error> {
        if self.info.transport != Transport::Wired {
            return Err(Error::UnsupportedTransport(self.info.transport));
        }
        let bytes = crate::feature::recv_feature_report(&self.file, WIRED_REPORT_ID)
            .map_err(|err| Error::from_io_at(err, &self.info.path))?;
        WiredReport::from_bytes(&bytes)
            .map_err(|err| Error::Protocol(format!("invalid wired report: {err:?}")))
    }

    fn recv_before(&self, deadline: Instant, want_command: Option<u8>) -> Result<Packet, Error> {
        loop {
            if !self.wait_readable(deadline)? {
                return Err(Error::Timeout);
            }
            // hidraw returns one report per read; a 20-byte buffer also
            // works on pipes in tests, where reports arrive as a stream.
            let mut buf = [0u8; PACKET_LEN];
            let n = (&self.file)
                .read(&mut buf)
                .map_err(|err| Error::from_io_at(err, &self.info.path))?;
            if n == 0 {
                return Err(Error::Io(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "hidraw node returned no data",
                )));
            }
            if n != PACKET_LEN || buf[0] != REPORT_ID {
                continue;
            }
            let packet = Packet::parse(&buf)?;
            if let Some(want) = want_command
                && packet.command().byte() != want
            {
                continue;
            }
            return Ok(packet);
        }
    }

    fn wait_readable(&self, deadline: Instant) -> Result<bool, Error> {
        loop {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return Ok(false);
            };
            let timeout = Timespec::try_from(remaining)
                .map_err(|_| Error::Io(io::Error::new(io::ErrorKind::InvalidInput, "timeout")))?;
            let mut fds = [PollFd::new(&self.file, PollFlags::IN)];
            match poll(&mut fds, Some(&timeout)) {
                Ok(0) => return Ok(false),
                // Any event (data or error/hangup): let the read surface it.
                Ok(_) => return Ok(!fds[0].revents().is_empty()),
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(err) => return Err(Error::from_io_at(err.into(), &self.info.path)),
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn from_file(file: File) -> Self {
        Self::from_file_with_transport(file, Transport::Dongle)
    }

    #[cfg(test)]
    pub(crate) fn from_file_with_transport(file: File, transport: Transport) -> Self {
        let (vid, pid) = match transport {
            Transport::Dongle => (0x3554, 0xfa09),
            Transport::Wired => (0x258a, 0x010c),
        };
        Connection {
            file,
            info: DeviceInfo {
                path: std::path::PathBuf::from("/dev/hidraw-test"),
                vid,
                pid,
                transport,
                firmware: None,
            },
        }
    }
}

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;
