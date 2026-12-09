//! Finding the F75's evdev nodes and reading them on a thread.
//!
//! Discovery walks up from each `/sys/class/input/event*` node to
//! its parent USB device and keeps only the nodes whose VID/PID
//! are an F75 (see [`DEVICES`]). The dongle exposes several nodes
//! (boot keyboard, NKRO keyboard, consumer and system controls,
//! a mouse); all are opened read-only and the reader keeps only
//! keyboard key events, so the extra nodes produce nothing.
//!
//! The reader thread polls the nodes with a short timeout, checks
//! a stop flag each time it wakes, and exits when it is set or
//! when sending on the channel fails because the receiver was
//! dropped. Dropping [`InputSource`] sets the flag and joins the
//! thread, so a dropped source never leaves a reader behind.
//! Nothing here ever grabs a device: typing is unaffected.

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::thread;

use rustix::event::PollFd;
use rustix::event::PollFlags;
use rustix::event::Timespec;
use rustix::fd::AsFd;
use rustix::fs::Mode;
use rustix::fs::OFlags;
use rustix::io::read as fd_read;

use crate::KeyEvent;
use crate::key::for_each_key_event;

#[cfg(test)]
#[path = "source_tests.rs"]
mod tests;

/// USB VID/PID pairs that are an F75: the 2.4G dongle and the
/// wired (Sinowealth) connection.
pub const DEVICES: [(&str, &str); 2] = [("3554", "fa09"), ("258a", "010c")];

/// How to grant access when a node is not readable. Shown to the
/// user verbatim in [`Error::PermissionDenied`].
pub const PERMISSION_HINT: &str = "install packaging/70-aula-f75.rules \
(the udev rule that grants the logged-in user access to the F75's \
input nodes), then run `udevadm control --reload && udevadm trigger \
--subsystem-match=input` and replug the dongle";

/// Why opening the F75's input nodes failed.
#[derive(Debug)]
pub enum Error {
    /// No evdev node belongs to an F75 right now.
    NotFound,
    /// A node exists but this user may not read it. Carries the
    /// path and [`PERMISSION_HINT`].
    PermissionDenied { path: PathBuf, hint: &'static str },
    /// Any other I/O failure, with the path it happened on.
    Io { path: PathBuf, source: io::Error },
    /// The reader thread could not be started.
    Spawn(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotFound => {
                write!(f, "no F75 evdev nodes found (3554:fa09 or 258a:010c)")
            }
            Error::PermissionDenied { path, hint } => {
                write!(f, "permission denied opening {}: {hint}", path.display())
            }
            Error::Io { path, source } => {
                write!(f, "I/O error on {}: {source}", path.display())
            }
            Error::Spawn(source) => write!(f, "could not start reader thread: {source}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            Error::Spawn(source) => Some(source),
            Error::NotFound | Error::PermissionDenied { .. } => None,
        }
    }
}

fn io_error(path: &Path, source: io::Error) -> Error {
    if source.kind() == io::ErrorKind::PermissionDenied {
        Error::PermissionDenied {
            path: path.to_path_buf(),
            hint: PERMISSION_HINT,
        }
    } else {
        Error::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

/// The evdev nodes under `/dev/input` that belong to an F75,
/// sorted by node number. Empty when no F75 is plugged in.
pub fn find_nodes() -> Result<Vec<PathBuf>, Error> {
    find_nodes_in(Path::new("/sys/class/input"), Path::new("/dev/input"))
}

fn find_nodes_in(sysfs_input: &Path, dev_input: &Path) -> Result<Vec<PathBuf>, Error> {
    let entries = fs::read_dir(sysfs_input).map_err(|source| io_error(sysfs_input, source))?;
    let mut numbered: Vec<(u32, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(number) = name
            .to_str()
            .and_then(|name| name.strip_prefix("event"))
            .and_then(|digits| digits.parse::<u32>().ok())
        else {
            continue;
        };
        let is_f75 = usb_ids_of(&entry.path()).is_some_and(|(vendor, product)| {
            DEVICES.iter().any(|&(v, p)| vendor == v && product == p)
        });
        if is_f75 {
            numbered.push((number, dev_input.join(name)));
        }
    }
    numbered.sort_by_key(|(number, _)| *number);
    Ok(numbered.into_iter().map(|(_, path)| path).collect())
}

/// The `(idVendor, idProduct)` of the USB device above an input
/// node, found by walking `device/..` in sysfs until a directory
/// carries both files. `None` when no ancestor is a USB device.
fn usb_ids_of(event_dir: &Path) -> Option<(String, String)> {
    let mut dir = fs::canonicalize(event_dir.join("device")).ok()?;
    for _ in 0..16 {
        let vendor = read_trimmed(dir.join("idVendor"));
        let product = read_trimmed(dir.join("idProduct"));
        if let (Some(vendor), Some(product)) = (vendor, product) {
            return Some((vendor, product));
        }
        dir = dir.parent()?.to_path_buf();
    }
    None
}

fn read_trimmed(path: PathBuf) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let trimmed = text.trim().to_owned();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// A running reader over the F75's key events.
///
/// [`InputSource::open`] discovers and opens the nodes, then
/// spawns the reader thread. Events arrive through [`recv`] /
/// [`try_recv`]. Dropping the source stops and joins the thread;
/// the device itself is never grabbed, so keystrokes keep going
/// to every other application as usual.
pub struct InputSource {
    nodes: Vec<PathBuf>,
    stop: Arc<AtomicBool>,
    receiver: Receiver<KeyEvent>,
    handle: Option<thread::JoinHandle<()>>,
}

impl InputSource {
    /// Read freely so that [`recv`] can block on the channel.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] when no F75 node exists,
    /// [`Error::PermissionDenied`] (with [`PERMISSION_HINT`]) when
    /// a node is not readable by this user.
    pub fn open() -> Result<Self, Error> {
        Self::open_nodes(find_nodes()?)
    }

    /// [`InputSource::open`] over an explicit node list. Every
    /// node is opened read-only up front, so a permission failure
    /// is reported here, not later on the reader thread.
    ///
    /// # Errors
    ///
    /// Same rules as [`InputSource::open`]; an empty list is
    /// [`Error::NotFound`].
    pub fn open_nodes(nodes: Vec<PathBuf>) -> Result<Self, Error> {
        if nodes.is_empty() {
            return Err(Error::NotFound);
        }
        let mut devices = Vec::with_capacity(nodes.len());
        for path in &nodes {
            devices.push(open_readonly(path)?);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, receiver) = mpsc::channel();
        let thread_stop = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name("aula-input".to_owned())
            .spawn(move || run_reader(devices, sender, thread_stop))
            .map_err(Error::Spawn)?;
        Ok(Self {
            nodes,
            stop,
            receiver,
            handle: Some(handle),
        })
    }

    /// The evdev nodes being read, in discovery order.
    pub fn nodes(&self) -> &[PathBuf] {
        &self.nodes
    }

    /// Block for the next key event. `None` once the reader
    /// thread has ended (source dropped, or every node went away).
    pub fn recv(&self) -> Option<KeyEvent> {
        self.receiver.recv().ok()
    }

    /// The next key event if one is already queued.
    pub fn try_recv(&self) -> Option<KeyEvent> {
        self.receiver.try_recv().ok()
    }
}

impl Drop for InputSource {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn open_readonly(path: &Path) -> Result<rustix::fd::OwnedFd, Error> {
    // Read-only, never grabbed: no EVIOCGRAB anywhere near this.
    rustix::fs::open(path, OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())
        .map_err(|source| io_error(path, io::Error::from(source)))
}

/// Poll, read and forward until stopped, the receiver is dropped,
/// or every device goes away. Runs on the reader thread.
fn run_reader(
    mut devices: Vec<rustix::fd::OwnedFd>,
    sender: mpsc::Sender<KeyEvent>,
    stop: Arc<AtomicBool>,
) {
    let mut buf = vec![0u8; 4096];
    while !devices.is_empty() && !stop.load(Ordering::SeqCst) {
        let mut polls: Vec<PollFd<'_>> = devices
            .iter()
            .map(|fd| PollFd::new(fd, PollFlags::IN))
            .collect();
        let timeout = Timespec {
            tv_sec: 0,
            tv_nsec: 100_000_000,
        };
        match rustix::event::poll(&mut polls, Some(&timeout)) {
            Ok(_) => {}
            Err(_) => continue,
        }
        // Ready indices, collected first so `devices` can shrink.
        let mut ready: Vec<usize> = Vec::new();
        for (index, poll) in polls.iter().enumerate() {
            if poll.revents().contains(PollFlags::IN)
                || poll.revents().contains(PollFlags::HUP)
                || poll.revents().contains(PollFlags::ERR)
            {
                ready.push(index);
            }
        }
        let mut gone: Vec<usize> = Vec::new();
        for index in ready {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            match fd_read(devices[index].as_fd(), &mut buf[..]) {
                Ok(0) => gone.push(index),
                Ok(count) => {
                    let mut send_failed = false;
                    for_each_key_event(&buf[..count], |event| {
                        if sender.send(event).is_err() {
                            send_failed = true;
                        }
                    });
                    if send_failed {
                        // Receiver dropped: stop the thread.
                        return;
                    }
                }
                Err(_) => gone.push(index),
            }
        }
        for index in gone.into_iter().rev() {
            devices.swap_remove(index);
        }
    }
}

impl fmt::Debug for InputSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InputSource")
            .field("nodes", &self.nodes)
            .finish_non_exhaustive()
    }
}
