use super::F75_ANSI;
use super::KeyId;
use super::Layout;

// The ANSI F75 has 80 keys plus a knob (AULA's product page and spec
// sheet: "80-key streamlined layout", "Number of Keys: 80 Keys"). Some
// retail listings say 81 keys; that count includes the knob, or is the
// ISO variant (81 keys + knob). See docs/layout.md.

#[test]
fn f75_ansi_has_80_keys_plus_knob() {
    assert_eq!(F75_ANSI.keys.len(), 80);
    assert!(F75_ANSI.knob.is_some());
}

#[test]
fn key_ids_are_unique() {
    for (i, a) in F75_ANSI.keys.iter().enumerate() {
        for b in &F75_ANSI.keys[i + 1..] {
            assert_ne!(a.id, b.id, "duplicate key id {:?}", a.id);
            assert!(!a.label.is_empty(), "empty label for {:?}", a.id);
        }
    }
    // Every key the layout names is present exactly once, by lookup.
    for k in F75_ANSI.keys {
        assert_eq!(F75_ANSI.key(k.id), Some(k));
    }
}

#[test]
fn no_two_keys_overlap() {
    for (i, a) in F75_ANSI.keys.iter().enumerate() {
        for b in &F75_ANSI.keys[i + 1..] {
            let overlap = a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
            assert!(!overlap, "{:?} overlaps {:?}", a.id, b.id);
        }
    }
}

#[test]
fn every_key_fits_inside_the_layout_bounds() {
    for k in F75_ANSI.keys {
        assert!(k.x >= 0.0 && k.y >= 0.0, "{:?} starts outside", k.id);
        assert!(
            k.x + k.w <= F75_ANSI.width && k.y + k.h <= F75_ANSI.height,
            "{:?} ends outside {}x{}",
            k.id,
            F75_ANSI.width,
            F75_ANSI.height
        );
        assert!(k.w > 0.0 && k.h > 0.0, "{:?} has no size", k.id);
    }
    if let Some(knob) = F75_ANSI.knob {
        assert!(knob.x >= 0.0 && knob.y >= 0.0);
        assert!(knob.x + knob.d <= F75_ANSI.width);
        assert!(knob.y + knob.d <= F75_ANSI.height);
        // The knob does not cover any key.
        for k in F75_ANSI.keys {
            let overlap = knob.x < k.x + k.w
                && k.x < knob.x + knob.d
                && knob.y < k.y + k.h
                && k.y < knob.y + knob.d;
            assert!(!overlap, "knob overlaps {:?}", k.id);
        }
    }
}

#[test]
fn rows_fit_within_width_without_gaps_between_neighbours() {
    // Within each row, keys sorted by x never cross the layout width and
    // contiguous neighbours touch or leave a gap, never overlap (checked
    // above) — the widest row is the one that sets the width.
    let mut rows: Vec<f32> = Vec::new();
    for k in F75_ANSI.keys {
        if !rows.contains(&k.y) {
            rows.push(k.y);
        }
    }
    assert_eq!(rows.len(), 6, "six rows: F row plus five main rows");
    for y in rows {
        let mut row: Vec<_> = F75_ANSI.keys.iter().filter(|k| k.y == y).collect();
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut cursor = 0.0f32;
        for k in &row {
            assert!(k.x >= cursor, "row at y={y} overlaps at {:?}", k.id);
            cursor = k.x + k.w;
        }
        assert!(
            cursor <= F75_ANSI.width,
            "row at y={y} ends at {cursor}, past width {}",
            F75_ANSI.width
        );
    }
}

#[test]
fn keys_with_usages_have_unique_hid_usages() {
    let mut seen = [false; 256];
    for k in F75_ANSI.keys {
        if !k.has_usage() {
            continue;
        }
        let slot = &mut seen[k.usage as usize];
        assert!(!*slot, "usage {:#04x} used twice (at {:?})", k.usage, k.id);
        *slot = true;
    }
    // 79 of the 80 keys have a usage: only Fn has none.
    let with_usage = F75_ANSI.keys.iter().filter(|k| k.has_usage()).count();
    assert_eq!(with_usage, 79);
}

#[test]
fn space_is_usage_0x2c_and_lookup_round_trips() {
    let space = F75_ANSI.key(KeyId::Space).expect("Space is present");
    assert_eq!(space.usage, 0x2C);
    assert_eq!(F75_ANSI.by_usage(0x2C), Some(space));
    for k in F75_ANSI.keys {
        if k.has_usage() {
            assert_eq!(F75_ANSI.by_usage(k.usage), Some(k));
        }
    }
    assert_eq!(F75_ANSI.by_usage(0), None);
}

#[test]
fn fn_key_has_no_usage_but_has_an_led() {
    let function = F75_ANSI.key(KeyId::Fn).expect("Fn is present");
    assert_eq!(function.usage, 0);
    assert!(!function.has_usage());
    assert_eq!(function.led, 53);
    assert_eq!(F75_ANSI.by_usage(0), None);
}

#[test]
fn every_key_has_a_unique_led_index() {
    let mut seen = [false; 256];
    for k in F75_ANSI.keys {
        let slot = &mut seen[k.led as usize];
        assert!(!*slot, "LED {} used twice (at {:?})", k.led, k.id);
        *slot = true;
        // Every key, Fn included, is addressable by LED index.
        assert_eq!(F75_ANSI.by_led(k.led), Some(k));
    }
    assert_eq!(F75_ANSI.keys.len(), 80);
    assert_eq!(F75_ANSI.key(KeyId::Space).unwrap().led, 35);
    assert_eq!(F75_ANSI.key(KeyId::U).unwrap().led, 44);
    assert_eq!(F75_ANSI.key(KeyId::Fn).unwrap().led, 53);
    assert_eq!(F75_ANSI.by_led(6), None);
}

#[test]
fn lookup_misses_return_none() {
    let layout = Layout {
        keys: &[],
        knob: None,
        width: 0.0,
        height: 0.0,
    };
    assert_eq!(layout.key(KeyId::Space), None);
    assert_eq!(layout.by_usage(0x2C), None);
    assert_eq!(layout.by_led(35), None);
}

#[test]
fn right_column_and_arrows_match_the_f75() {
    // Right-hand column, top to bottom, above the Right arrow.
    let column = [
        (KeyId::Delete, 1.25),
        (KeyId::PageUp, 2.25),
        (KeyId::PageDown, 3.25),
        (KeyId::End, 4.25),
        (KeyId::RightArrow, 5.25),
    ];
    for (id, y) in column {
        let k = F75_ANSI.key(id).expect("column key is present");
        assert_eq!(k.y, y, "{id:?} row");
        assert_eq!(k.x + k.w, F75_ANSI.width, "{id:?} ends at the right edge");
    }
    // Up sits over Down, Left of End; Left sits left of Down.
    let up = F75_ANSI.key(KeyId::UpArrow).unwrap();
    let down = F75_ANSI.key(KeyId::DownArrow).unwrap();
    let left = F75_ANSI.key(KeyId::LeftArrow).unwrap();
    assert_eq!(up.x, down.x);
    assert_eq!(left.x + left.w, down.x);
    // There is a Right Alt position on a standard board, but on the F75
    // Fn follows the spacebar directly, and then Right Ctrl.
    let space = F75_ANSI.key(KeyId::Space).unwrap();
    let function = F75_ANSI.key(KeyId::Fn).unwrap();
    let right_ctrl = F75_ANSI.key(KeyId::RightControl).unwrap();
    assert_eq!(space.x + space.w, function.x);
    assert_eq!(function.x + function.w, right_ctrl.x);
}

#[test]
fn knob_sits_above_the_right_hand_column() {
    let knob = F75_ANSI.knob.expect("F75 has a knob");
    let right = F75_ANSI.key(KeyId::RightArrow).unwrap();
    assert_eq!(knob.x, right.x);
    assert_eq!(knob.y, 0.0);
}
