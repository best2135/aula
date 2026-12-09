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
fn missing_sysfs_root_is_empty_not_error() {
    let missing = std::env::temp_dir().join(format!("aula-hid-nope-{}", std::process::id()));
    let _ = fs::remove_dir_all(&missing);
    assert_eq!(discover_at(&missing).unwrap(), Vec::new());
}
