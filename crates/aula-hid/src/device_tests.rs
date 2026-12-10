#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn fake_sysfs(nodes: &[(&str, &str, &[u8])]) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("aula-hid-sysfs-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for (name, uevent, descriptor) in nodes {
        let dir = root.join(name).join("device");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("uevent"), uevent).unwrap();
        fs::write(dir.join("report_descriptor"), descriptor).unwrap();
    }
    root
}

fn uevent(vid: u16, pid: u16) -> String {
    format!("DRIVER=hid-generic\nHID_ID=0003:{vid:04X}:{pid:04X}\nHID_NAME=x\n")
}

#[test]
fn parses_hid_id() {
    assert_eq!(
        parse_hid_id(&uevent(0x3554, 0xfa09)),
        Some((0x3554, 0xfa09))
    );
    assert_eq!(parse_hid_id("HID_NAME=x\n"), None);
    assert_eq!(parse_hid_id("HID_ID=0003:zzzz:fa09\n"), None);
}

#[test]
fn discovery_matches_vendor_pages_only() {
    // Interface 0 of the dongle: boot keyboard, pages 0x01/0x07. No match.
    let boot = [0x05, 0x01, 0x09, 0x06, 0xa1, 0x01, 0xc0];
    // Interface 1 of the dongle: vendor page 0xFF02. Match.
    let dongle = [0x06, 0x02, 0xff, 0x09, 0x02, 0xa1, 0x01, 0xc0];
    // Wired: vendor page 0xFF00. Match as Wired.
    let wired = [0x06, 0x00, 0xff, 0x09, 0x00, 0xa1, 0x01, 0xc0];
    let root = fake_sysfs(&[
        ("hidraw4", &uevent(0x3554, 0xfa09), &boot[..]),
        ("hidraw5", &uevent(0x3554, 0xfa09), &dongle[..]),
        ("hidraw6", &uevent(0x1532, 0x00b7), &dongle[..]),
        ("hidraw9", &uevent(0x258a, 0x010c), &wired[..]),
    ]);
    let found = discover_at(&root).unwrap();
    let _ = fs::remove_dir_all(&root);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].path, PathBuf::from("/dev/hidraw5"));
    assert_eq!(found[0].transport, Transport::Dongle);
    assert_eq!(found[0].vid, 0x3554);
    assert_eq!(found[0].pid, 0xfa09);
    assert_eq!(found[1].path, PathBuf::from("/dev/hidraw9"));
    assert_eq!(found[1].transport, Transport::Wired);
}

#[test]
fn firmware_version_parses_sysfs_and_formats_like_oem() {
    // "3001" is the real dongle's sysfs bcdDevice. The OEM prints
    // V%X.%X.%X on (v >> 8) & 0xff, (v >> 4) & 0xf, v & 0xf.
    let fw = FirmwareVersion::from_sysfs_str("3001\n").unwrap();
    assert_eq!(fw.raw(), 0x3001);
    assert_eq!(fw.to_string(), "V30.0.1");
    assert_eq!(
        FirmwareVersion::from_bcd_device(0x0102).to_string(),
        "V1.0.2"
    );
    assert_eq!(
        FirmwareVersion::from_bcd_device(0x1234).to_string(),
        "V12.3.4"
    );
    assert_eq!(FirmwareVersion::from_sysfs_str(""), None);
    assert_eq!(FirmwareVersion::from_sysfs_str("nope\n"), None);
    assert_eq!(FirmwareVersion::from_sysfs_str("12345\n"), None);
}

#[test]
fn firmware_walks_up_to_the_matching_usb_device() {
    // Layout like real sysfs: <usb>/bcdDevice+idVendor above
    // <usb>/<interface>/<hid>/ (the hidraw node's device dir), with a
    // hub ancestor above that carries a different vendor.
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("aula-hid-fw-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let usb = root.join("1-2");
    let hid = usb.join("1-2:1.1").join("0003:3554:FA09.0006");
    fs::create_dir_all(&hid).unwrap();
    fs::write(usb.join("idVendor"), "3554\n").unwrap();
    fs::write(usb.join("bcdDevice"), "3001\n").unwrap();
    fs::write(root.join("idVendor"), "1d6b\n").unwrap();
    fs::write(root.join("bcdDevice"), "0703\n").unwrap();
    let fw = firmware_version(&hid, 0x3554).unwrap();
    assert_eq!(fw.raw(), 0x3001);
    assert_eq!(fw.to_string(), "V30.0.1");
    // A different vendor does not match the dongle.
    assert_eq!(firmware_version(&hid, 0x258a), None);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn discovery_carries_firmware_from_parent_usb_device() {
    let dongle = [0x06, 0x02, 0xff, 0x09, 0x02, 0xa1, 0x01, 0xc0];
    let root = fake_sysfs(&[("hidraw5", &uevent(0x3554, 0xfa09), &dongle[..])]);
    // The hidraw node's parent dir stands in for the USB device.
    fs::write(root.join("hidraw5").join("idVendor"), "3554\n").unwrap();
    fs::write(root.join("hidraw5").join("bcdDevice"), "3001\n").unwrap();
    let found = discover_at(&root).unwrap();
    let _ = fs::remove_dir_all(&root);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].firmware, FirmwareVersion::from_sysfs_str("3001"));
}

fn info(transport: Transport, node: &str) -> DeviceInfo {
    let (vid, pid) = match transport {
        Transport::Dongle => (0x3554, 0xfa09),
        Transport::Wired => (0x258a, 0x010c),
    };
    DeviceInfo {
        path: PathBuf::from(format!("/dev/{node}")),
        vid,
        pid,
        transport,
        firmware: None,
    }
}

#[test]
fn find_prefers_wired_over_dongle() {
    // find() prefers wired: a wired F75 only enumerates when plugged
    // in and switched to wired mode, unlike the always-plugged dongle.
    let dongle = info(Transport::Dongle, "hidraw5");
    let wired = info(Transport::Wired, "hidraw9");
    assert_eq!(
        preferred(&[dongle.clone(), wired.clone()]),
        Some(wired.clone())
    );
    assert_eq!(preferred(&[wired.clone(), dongle]), Some(wired));
}

#[test]
fn find_transport_picks_the_requested_transport() {
    let dongle = info(Transport::Dongle, "hidraw5");
    let wired = info(Transport::Wired, "hidraw9");
    let devices = [dongle.clone(), wired.clone()];
    assert_eq!(pick_transport(&devices, Transport::Dongle), Some(dongle));
    assert_eq!(pick_transport(&devices, Transport::Wired), Some(wired));
    assert_eq!(
        pick_transport(&[info(Transport::Dongle, "hidraw5")], Transport::Wired),
        None
    );
    assert_eq!(preferred(&[]), None);
}

#[test]
fn missing_sysfs_root_is_empty_not_error() {
    let missing = std::env::temp_dir().join(format!("aula-hid-nope-{}", std::process::id()));
    let _ = fs::remove_dir_all(&missing);
    assert_eq!(discover_at(&missing).unwrap(), Vec::new());
}
