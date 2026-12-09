use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use super::DEVICES;
use super::Error;
use super::InputSource;
use super::PERMISSION_HINT;
use super::find_nodes_in;

fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("aula-input-test-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("temp dir");
    root
}

/// Build a fake sysfs: `usb/` holds one USB device per entry in
/// `devices`, each `eventN` gets a `device` dir linked (by path
/// nesting) under its USB device.
fn fake_sysfs(root: &std::path::Path, devices: &[(&str, &str, &[u32])]) -> PathBuf {
    let sysfs = root.join("sys").join("class").join("input");
    for (index, (vendor, product, events)) in devices.iter().enumerate() {
        let usb = root.join("usb").join(index.to_string());
        fs::create_dir_all(&usb).expect("usb dir");
        fs::write(usb.join("idVendor"), format!("{vendor}\n")).expect("vendor");
        fs::write(usb.join("idProduct"), format!("{product}\n")).expect("product");
        for &event in events.iter() {
            // Real shape: sysfs eventN -> usb/inputN/eventN, and
            // eventN/device -> ../inputN.
            let input = usb.join(format!("input{event}"));
            let node = input.join(format!("event{event}"));
            fs::create_dir_all(&node).expect("node dir");
            #[cfg(unix)]
            std::os::unix::fs::symlink("..", node.join("device")).expect("device link");
            let link = sysfs.join(format!("event{event}"));
            if let Some(parent) = link.parent() {
                let _ = fs::create_dir_all(parent);
            }
            #[cfg(unix)]
            std::os::unix::fs::symlink(&node, &link).expect("symlink");
        }
    }
    sysfs
}

#[test]
fn discovery_keeps_only_f75_nodes_sorted() {
    let root = temp_root("discovery");
    let sysfs = fake_sysfs(
        &root,
        &[
            ("3554", "fa09", &[257, 29]), // dongle, unsorted on purpose
            ("258a", "010c", &[300]),     // wired
            ("046d", "c52b", &[31]),      // some other keyboard
            ("3554", "1234", &[32]),      // same vendor, wrong product
        ],
    );
    let dev = root.join("dev").join("input");
    let nodes = find_nodes_in(&sysfs, &dev).expect("discovery");
    assert_eq!(
        nodes,
        vec![
            dev.join("event29"),
            dev.join("event257"),
            dev.join("event300"),
        ]
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn discovery_empty_when_no_f75() {
    let root = temp_root("empty");
    let sysfs = fake_sysfs(&root, &[("046d", "c52b", &[5])]);
    let nodes = find_nodes_in(&sysfs, &root.join("dev")).expect("discovery");
    assert!(nodes.is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn known_devices_are_the_f75_pair() {
    assert_eq!(DEVICES, [("3554", "fa09"), ("258a", "010c")]);
    assert!(PERMISSION_HINT.contains("70-aula-f75.rules"));
    assert!(PERMISSION_HINT.contains("udevadm"));
}

#[test]
fn open_empty_is_not_found() {
    match InputSource::open_nodes(Vec::new()) {
        Err(Error::NotFound) => {}
        Err(other) => panic!("expected NotFound, got {other:?}"),
        Ok(_) => panic!("expected NotFound, got a live source"),
    }
}

#[test]
fn open_missing_node_is_typed_io_error() {
    let missing = std::env::temp_dir().join("aula-input-test-no-such-node");
    match InputSource::open_nodes(vec![missing.clone()]) {
        Err(Error::Io { path, .. }) => assert_eq!(path, missing),
        Err(other) => panic!("expected Io, got {other:?}"),
        Ok(_) => panic!("expected Io, got a live source"),
    }
}

#[test]
fn permission_denied_display_carries_hint() {
    let error = Error::PermissionDenied {
        path: PathBuf::from("event29"),
        hint: PERMISSION_HINT,
    };
    let text = error.to_string();
    assert!(text.contains("event29"));
    assert!(text.contains("70-aula-f75.rules"));
}

#[test]
fn opening_a_regular_file_spawns_and_drops_cleanly() {
    // A plain file is a readable stand-in for a node that never
    // produces events: polling it times out, and dropping the
    // source must join the reader thread promptly.
    let root = temp_root("regular");
    let node = root.join("event0");
    fs::write(&node, b"").expect("node file");
    let started = std::time::Instant::now();
    let source = InputSource::open_nodes(vec![node]).expect("open");
    assert_eq!(source.try_recv(), None);
    drop(source);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "drop took {:?}",
        started.elapsed()
    );
    let _ = fs::remove_dir_all(&root);
}
