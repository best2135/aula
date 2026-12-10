//! Key presses from the AULA F75, read from Linux evdev.
//!
//! Reactive lighting effects need to know which F75 key was pressed
//! even when the Aula window is not focused, so this crate reads the
//! keyboard's evdev nodes directly and reports each press as a USB
//! HID keyboard usage ID ([`KeyEvent::usage`]).
//!
//! Only the F75 is ever opened. Discovery matches the parent USB
//! device's VID/PID in sysfs (`3554:fa09` for the 2.4G dongle,
//! `258a:010c` wired) before a node is touched, so no other
//! keyboard's keystrokes are read, logged or forwarded. Reading
//! keystrokes is sensitive; keeping the scope to this one keyboard
//! is the point of the matching, not an accident of it.
//!
//! The device is opened read-only and is never grabbed
//! (no `EVIOCGRAB`), so typing keeps working exactly as before
//! while we watch.
//!
//! Opening a node the user cannot read fails with
//! [`Error::PermissionDenied`], which carries the udev hint: install
//! `packaging/70-aula-f75.rules`, which grants the logged-in user
//! access to the F75's input nodes only.

mod key;
mod recorder;
mod source;

pub use key::KeyEvent;
pub use key::usage_for_evdev_code;
pub use recorder::DEFAULT_MAX_DELAY_MS;
pub use recorder::DelayMode;
pub use recorder::RecordedStep;
pub use recorder::RecorderConfig;
pub use recorder::RecorderEffect;
pub use recorder::RecorderEvent;
pub use recorder::RecorderState;
pub use recorder::step;
pub use source::DEVICES;
pub use source::Error;
pub use source::InputSource;
pub use source::PERMISSION_HINT;
pub use source::find_nodes;
