use aula_proto::KeyId;

use super::*;

fn index_of(id: KeyId) -> usize {
    F75_ANSI.keys.iter().position(|k| k.id == id).unwrap()
}

#[test]
fn presses_count_once_per_press_not_per_repeat() {
    let mut t = KeyTest::default();
    t.key(0x04, true);
    t.key(0x04, true);
    t.key(0x04, false);
    t.key(0x04, true);
    let a = index_of(KeyId::A);
    assert_eq!(t.counts[a], 2);
    assert_eq!(t.total, 2);
    assert!(t.down[a]);
    assert_eq!(t.tested(), 1);
}

#[test]
fn recent_keeps_the_newest_presses_first() {
    let mut t = KeyTest::default();
    for usage in 0x04..0x04 + 10 {
        t.key(usage, true);
        t.key(usage, false);
    }
    assert_eq!(t.recent.len(), 8);
    assert_eq!(t.recent[0], index_of(KeyId::J));
}

#[test]
fn usages_off_the_layout_are_ignored() {
    let mut t = KeyTest::default();
    t.key(0x68, true);
    t.key(0, true);
    assert_eq!(t.total, 0);
}
