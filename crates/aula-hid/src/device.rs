use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::descriptor::usage_pages;
use crate::error::Error;

/// How the keyboard reaches the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    /// 2.4G dongle: USB `3554:fa09`, interface 1, usage page `0xFF02`.
    Dongle,
    /// Wired USB: `258a:010c`, interface 1, usage page `0xFF00`.
    /// Carries 520-byte feature reports (see `Connection`).
    Wired,
}

impl Transport {
    fn ids(self) -> (u16, u16, u16) {
        match self {
            Transport::Dongle => (0x3554, 0xfa09, 0xff02),
            Transport::Wired => (0x258a, 0x010c, 0xff00),
        }
    }
}

/// The USB `bcdDevice` word of the parent USB device: the firmware
/// version the OEM software shows (it is not in any vendor packet;
/// see `docs/protocol/oem/status-and-knob.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FirmwareVersion(pub u16);

impl FirmwareVersion {
    pub fn from_bcd_device(word: u16) -> FirmwareVersion {
        FirmwareVersion(word)
    }

    /// Parses a sysfs `bcdDevice` string (four hex digits, e.g.
    /// `"3001\n"` on the real dongle).
    pub fn from_sysfs_str(text: &str) -> Option<FirmwareVersion> {
        u16::from_str_radix(text.trim(), 16)
            .ok()
            .map(FirmwareVersion)
    }

    pub fn raw(self) -> u16 {
        self.0
    }
}

impl fmt::Display for FirmwareVersion {
    /// The OEM format `"V%X.%X.%X"`: `(v >> 8) & 0xff`, `(v >> 4) & 0xf`,
    /// `v & 0xf`, each printed in hex.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let v = self.0;
        write!(
            f,
            "V{:X}.{:X}.{:X}",
            (v >> 8) & 0xff,
            (v >> 4) & 0xf,
            v & 0xf
        )
    }
}

/// A hidraw node that looks like an AULA keyboard's vendor channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub path: PathBuf,
    pub vid: u16,
    pub pid: u16,
    pub transport: Transport,
    /// USB `bcdDevice` of the parent USB device, when readable.
    pub firmware: Option<FirmwareVersion>,
}

/// Finds every AULA keyboard hidraw node under `/sys/class/hidraw`.
///
/// A node matches when its `uevent` `HID_ID` carries a known VID/PID and
/// its report descriptor declares the transport's vendor usage page.
/// Results are sorted by hidraw node name so output is stable.
pub fn discover() -> Result<Vec<DeviceInfo>, Error> {
    discover_at(Path::new("/sys/class/hidraw"))
}

pub(crate) fn discover_at(root: &Path) -> Result<Vec<DeviceInfo>, Error> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(Error::from_io(err)),
    };
    let mut names: Vec<std::ffi::OsString> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .collect();
    names.sort();

    let mut devices = Vec::new();
    for name in names {
        let Some(name) = name.to_str() else {
            continue;
        };
        let device_dir = root.join(name).join("device");
        let Ok(uevent) = fs::read_to_string(device_dir.join("uevent")) else {
            continue;
        };
        let Some((vid, pid)) = parse_hid_id(&uevent) else {
            continue;
        };
        let descriptor = fs::read(device_dir.join("report_descriptor")).unwrap_or_default();
        let pages = usage_pages(&descriptor);
        for transport in [Transport::Dongle, Transport::Wired] {
            let (want_vid, want_pid, want_page) = transport.ids();
            if vid == want_vid && pid == want_pid && pages.contains(&want_page) {
                devices.push(DeviceInfo {
                    path: PathBuf::from(format!("/dev/{name}")),
                    vid,
                    pid,
                    transport,
                    firmware: firmware_version(&device_dir, vid),
                });
            }
        }
    }
    Ok(devices)
}

/// The first discovered device, preferring wired over the dongle.
///
/// A wired F75 only enumerates when plugged in and switched to
/// wired mode, whereas the dongle stays plugged in permanently, so
/// when both are present the wired keyboard is the connected one.
pub fn find() -> Result<DeviceInfo, Error> {
    let devices = discover()?;
    preferred(&devices).ok_or(Error::NotFound)
}

/// The first discovered device on `transport`.
pub fn find_transport(transport: Transport) -> Result<DeviceInfo, Error> {
    let devices = discover()?;
    pick_transport(&devices, transport).ok_or(Error::NotFound)
}

fn preferred(devices: &[DeviceInfo]) -> Option<DeviceInfo> {
    devices
        .iter()
        .find(|d| d.transport == Transport::Wired)
        .or_else(|| devices.first())
        .cloned()
}

fn pick_transport(devices: &[DeviceInfo], transport: Transport) -> Option<DeviceInfo> {
    devices.iter().find(|d| d.transport == transport).cloned()
}

/// Reads the `bcdDevice` of the USB device above a hidraw node.
///
/// Walks from the node's device directory up its ancestors (the HID
/// device, then its USB interface, then the USB device itself) and
/// takes the first directory whose `idVendor` matches `vid` and that
/// carries a `bcdDevice`. The vendor check keeps a hub/root ancestor
/// from being mistaken for the device. `None` when no ancestor
/// qualifies (e.g. a fake sysfs tree in tests with no USB parent).
fn firmware_version(device_dir: &Path, vid: u16) -> Option<FirmwareVersion> {
    let resolved = fs::canonicalize(device_dir).ok()?;
    for ancestor in resolved.ancestors() {
        let Ok(vendor) = fs::read_to_string(ancestor.join("idVendor")) else {
            continue;
        };
        if u16::from_str_radix(vendor.trim(), 16).ok() != Some(vid) {
            continue;
        }
        return fs::read_to_string(ancestor.join("bcdDevice"))
            .ok()
            .and_then(|text| FirmwareVersion::from_sysfs_str(&text));
    }
    None
}

/// Parses `HID_ID=0003:VVVV:PPPP` (bus:VID:PID, hex) out of a uevent file.
pub fn parse_hid_id(uevent: &str) -> Option<(u16, u16)> {
    let line = uevent.lines().find(|l| l.starts_with("HID_ID="))?;
    let mut parts = line["HID_ID=".len()..].split(':');
    let _bus = parts.next()?;
    let vid = u16::from_str_radix(parts.next()?, 16).ok()?;
    let pid = u16::from_str_radix(parts.next()?, 16).ok()?;
    Some((vid, pid))
}

#[cfg(test)]
#[path = "device_tests.rs"]
mod tests;
