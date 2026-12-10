use std::fmt;
use std::io;
use std::path::PathBuf;

use aula_proto::{ParseError, TransferError};

use crate::device::Transport;

/// Failures from device discovery and packet I/O.
#[derive(Debug)]
pub enum Error {
    /// No matching keyboard hidraw node was found.
    NotFound,
    /// The hidraw node exists but cannot be opened; see the install hint.
    PermissionDenied(PathBuf),
    /// No matching reply arrived within the caller's timeout.
    Timeout,
    /// The transport was discovered but packet I/O is not implemented for it.
    UnsupportedTransport(Transport),
    /// An OS I/O failure other than permission denied.
    Io(io::Error),
    /// Bytes from the device did not parse as a valid packet.
    Parse(ParseError),
    /// A multi-packet read or write exhausted its retries.
    Transfer(TransferError),
    /// Bytes from the device parsed as packets but did not decode as
    /// the typed block the caller asked for.
    Protocol(String),
}

impl Error {
    pub(crate) fn from_io(err: io::Error) -> Self {
        if err.kind() == io::ErrorKind::PermissionDenied {
            Error::PermissionDenied(PathBuf::new())
        } else {
            Error::Io(err)
        }
    }

    pub(crate) fn from_io_at(err: io::Error, path: &std::path::Path) -> Self {
        if err.kind() == io::ErrorKind::PermissionDenied {
            Error::PermissionDenied(path.to_path_buf())
        } else {
            Error::Io(err)
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotFound => f.write_str("no AULA keyboard hidraw device found"),
            Error::PermissionDenied(path) if path.as_os_str().is_empty() => {
                f.write_str("permission denied opening the hidraw device")
            }
            Error::PermissionDenied(path) => write!(
                f,
                "permission denied opening {}; install packaging/70-aula-f75.rules \
                 (see the packaging folder) and replug the dongle",
                path.display()
            ),
            Error::Timeout => f.write_str("timed out waiting for a reply from the keyboard"),
            Error::UnsupportedTransport(transport) => {
                write!(
                    f,
                    "packet I/O is not implemented for the {transport:?} transport"
                )
            }
            Error::Io(err) => write!(f, "I/O error: {err}"),
            Error::Parse(err) => write!(f, "invalid packet from the keyboard: {err:?}"),
            Error::Transfer(TransferError::ReadFailed { command, sub }) => write!(
                f,
                "read of command 0x{command:02x} sub-mode {sub} failed after retries"
            ),
            Error::Transfer(TransferError::WriteFailed { command, index }) => write!(
                f,
                "write of command 0x{command:02x} packet {index} failed after retries"
            ),
            Error::Protocol(message) => {
                write!(f, "invalid data from the keyboard: {message}")
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Error::from_io(err)
    }
}

impl From<ParseError> for Error {
    fn from(err: ParseError) -> Self {
        Error::Parse(err)
    }
}

impl From<TransferError> for Error {
    fn from(err: TransferError) -> Self {
        Error::Transfer(err)
    }
}
