#![allow(clippy::unwrap_used)]

use super::*;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

use crate::macros::SavedMacro;
use crate::macros::StoredAction;
use crate::profile::KeyMacroBinding;
use crate::profile::MacroId;
use crate::profile::ProfileId;
use crate::profile::StoredLayer;
use crate::profile::StoredRepeat;
use crate::store::StoreError;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn test_dir(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "aula-store-compile-test-{}-{label}-{n}",
        std::process::id()
    ));
    let _removed = fs::remove_dir_all(&dir);
    dir
}

fn cleanup(dir: &Path) {
    let _removed = fs::remove_dir_all(dir);
}

fn tap_macro(id: MacroId, name: &str, usage: u8) -> SavedMacro {
    SavedMacro {
        id,
        name: name.to_string(),
        repeat: StoredRepeat::Times(1),
        actions: vec![StoredAction::KeyDown(usage), StoredAction::KeyUp(usage)],
    }
}

fn make_macro(store: &mut Store, name: &str, usage: u8) -> MacroId {
    let id = store.create_macro(name).unwrap();
    store.update_macro(&tap_macro(id, name, usage)).unwrap();
    id
}

fn set_bindings(store: &mut Store, profile_id: ProfileId, bindings: Vec<KeyMacroBinding>) {
    let mut profile = store.profile(profile_id).unwrap().clone();
    profile.macro_bindings = bindings;
    store.update_profile(&profile).unwrap();
}

fn binding(
    layer: StoredLayer,
    led_index: u8,
    macro_id: MacroId,
    repeat: StoredRepeat,
) -> KeyMacroBinding {
    KeyMacroBinding {
        layer,
        led_index,
        macro_id,
        repeat,
    }
}

#[test]
fn compile_without_bindings_returns_stored_blocks_and_empty_buffer() {
    let dir = test_dir("empty");
    let store = Store::open(dir.clone()).unwrap();
    let profile_id = store.list_profiles()[0];
    let compiled = store.compile_profile(profile_id).unwrap();
    assert_eq!(compiled.led, aula_proto::f75_default_led_block());
    assert_eq!(
        compiled.normal_layer,
        aula_proto::f75_default_normal_layer()
    );
    assert_eq!(compiled.fn_layer, aula_proto::f75_default_fn_layer());
    assert_eq!(compiled.colors, aula_proto::f75_default_color_table());
    assert_eq!(compiled.palette, aula_proto::f75_default_rgb_table());
    assert!(compiled.macro_buffer.is_empty());
    cleanup(&dir);
}

#[test]
fn compile_unknown_profile_is_profile_not_found() {
    let dir = test_dir("unknown-profile");
    let store = Store::open(dir.clone()).unwrap();
    assert!(matches!(
        store.compile_profile(ProfileId(999)).unwrap_err(),
        StoreError::ProfileNotFound(ProfileId(999))
    ));
    cleanup(&dir);
}

#[test]
fn unbound_macros_are_excluded_from_the_buffer() {
    let dir = test_dir("unbound");
    let mut store = Store::open(dir.clone()).unwrap();
    let profile_id = store.list_profiles()[0];
    let _unbound = make_macro(&mut store, "unbound", 0x04);
    let bound = make_macro(&mut store, "bound", 0x05);
    set_bindings(
        &mut store,
        profile_id,
        vec![binding(
            StoredLayer::Normal,
            3,
            bound,
            StoredRepeat::Times(2),
        )],
    );

    let compiled = store.compile_profile(profile_id).unwrap();
    let bound_proto = store.get_macro(bound).unwrap().to_proto().unwrap();
    assert_eq!(
        compiled.macro_buffer,
        aula_proto::encode_macro_buffer(&[bound_proto]).unwrap()
    );
    assert_eq!(
        compiled.normal_layer.entries[3],
        aula_proto::KeyAction::Macro {
            mode: 1,
            count: 2,
            buffer_id_minus_one: 0,
        }
    );
    // Unbound entries keep their factory defaults.
    assert_eq!(
        compiled.normal_layer.entries[0],
        aula_proto::f75_default_action(aula_proto::Layer::Normal, 0).unwrap()
    );
    assert_eq!(compiled.fn_layer, aula_proto::f75_default_fn_layer());
    cleanup(&dir);
}

#[test]
fn layer_order_patching_assigns_buffer_ids_by_layer_then_key() {
    let dir = test_dir("layer-order");
    let mut store = Store::open(dir.clone()).unwrap();
    let profile_id = store.list_profiles()[0];
    let m0 = make_macro(&mut store, "m0", 0x04);
    let m1 = make_macro(&mut store, "m1", 0x05);
    let m2 = make_macro(&mut store, "m2", 0x06);
    let m3 = make_macro(&mut store, "m3", 0x07);
    // Deliberately reversed OEM order: Fn entries first, and
    // higher LED indices before lower ones within each layer.
    set_bindings(
        &mut store,
        profile_id,
        vec![
            binding(StoredLayer::Fn, 2, m3, StoredRepeat::Unset),
            binding(
                StoredLayer::Normal,
                10,
                m2,
                StoredRepeat::UntilAnyKeyPressed,
            ),
            binding(StoredLayer::Fn, 1, m1, StoredRepeat::UntilReleased),
            binding(StoredLayer::Normal, 5, m0, StoredRepeat::Times(4)),
        ],
    );

    let compiled = store.compile_profile(profile_id).unwrap();
    // First-seen assignment in OEM order: Normal 5, Normal 10,
    // Fn 1, Fn 2.
    let assigned = [m0, m2, m1, m3]
        .iter()
        .map(|id| store.get_macro(*id).unwrap().to_proto().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        compiled.macro_buffer,
        aula_proto::encode_macro_buffer(&assigned).unwrap()
    );
    assert_eq!(
        compiled.normal_layer.entries[5],
        aula_proto::KeyAction::Macro {
            mode: 1,
            count: 4,
            buffer_id_minus_one: 0,
        }
    );
    assert_eq!(
        compiled.normal_layer.entries[10],
        aula_proto::KeyAction::Macro {
            mode: 4,
            count: 1,
            buffer_id_minus_one: 1,
        }
    );
    assert_eq!(
        compiled.fn_layer.entries[1],
        aula_proto::KeyAction::Macro {
            mode: 2,
            count: 1,
            buffer_id_minus_one: 2,
        }
    );
    assert_eq!(
        compiled.fn_layer.entries[2],
        aula_proto::KeyAction::Macro {
            mode: 0,
            count: 1,
            buffer_id_minus_one: 3,
        }
    );
    cleanup(&dir);
}

#[test]
fn shared_macro_reuses_one_buffer_id_across_layers() {
    let dir = test_dir("shared");
    let mut store = Store::open(dir.clone()).unwrap();
    let profile_id = store.list_profiles()[0];
    let shared = make_macro(&mut store, "shared", 0x04);
    make_macro(&mut store, "unbound", 0x05);
    set_bindings(
        &mut store,
        profile_id,
        vec![
            binding(StoredLayer::Fn, 7, shared, StoredRepeat::UntilReleased),
            binding(StoredLayer::Normal, 7, shared, StoredRepeat::Times(3)),
        ],
    );

    let compiled = store.compile_profile(profile_id).unwrap();
    let proto = store.get_macro(shared).unwrap().to_proto().unwrap();
    assert_eq!(
        compiled.macro_buffer,
        aula_proto::encode_macro_buffer(&[proto]).unwrap()
    );
    assert_eq!(
        compiled.normal_layer.entries[7],
        aula_proto::KeyAction::Macro {
            mode: 1,
            count: 3,
            buffer_id_minus_one: 0,
        }
    );
    assert_eq!(
        compiled.fn_layer.entries[7],
        aula_proto::KeyAction::Macro {
            mode: 2,
            count: 1,
            buffer_id_minus_one: 0,
        }
    );
    cleanup(&dir);
}

#[test]
fn missing_bound_macro_is_macro_not_found() {
    let dir = test_dir("missing-macro");
    let mut store = Store::open(dir.clone()).unwrap();
    let profile_id = store.list_profiles()[0];
    set_bindings(
        &mut store,
        profile_id,
        vec![binding(
            StoredLayer::Normal,
            4,
            MacroId(999),
            StoredRepeat::Times(1),
        )],
    );
    assert!(matches!(
        store.compile_profile(profile_id).unwrap_err(),
        StoreError::MacroNotFound(MacroId(999))
    ));
    cleanup(&dir);
}

#[test]
fn invalid_binding_repeat_is_invalid_data() {
    let dir = test_dir("invalid-repeat");
    let mut store = Store::open(dir.clone()).unwrap();
    let profile_id = store.list_profiles()[0];
    let macro_id = make_macro(&mut store, "tap", 0x04);
    set_bindings(
        &mut store,
        profile_id,
        vec![binding(
            StoredLayer::Normal,
            4,
            macro_id,
            StoredRepeat::Times(0),
        )],
    );
    assert!(matches!(
        store.compile_profile(profile_id).unwrap_err(),
        StoreError::InvalidData(_)
    ));
    cleanup(&dir);
}

#[test]
fn invalid_macro_repeat_is_invalid_data() {
    let dir = test_dir("invalid-macro-repeat");
    let mut store = Store::open(dir.clone()).unwrap();
    let profile_id = store.list_profiles()[0];
    let macro_id = store.create_macro("bad-repeat").unwrap();
    store
        .update_macro(&SavedMacro {
            id: macro_id,
            name: "bad-repeat".to_string(),
            repeat: StoredRepeat::Times(0),
            actions: vec![StoredAction::KeyDown(0x04), StoredAction::KeyUp(0x04)],
        })
        .unwrap();
    set_bindings(
        &mut store,
        profile_id,
        vec![binding(
            StoredLayer::Normal,
            4,
            macro_id,
            StoredRepeat::Times(1),
        )],
    );
    assert!(matches!(
        store.compile_profile(profile_id).unwrap_err(),
        StoreError::InvalidData(_)
    ));
    cleanup(&dir);
}

#[test]
fn oversized_macro_buffer_is_invalid_data() {
    let dir = test_dir("oversized");
    let mut store = Store::open(dir.clone()).unwrap();
    let profile_id = store.list_profiles()[0];
    let macro_id = store.create_macro("big").unwrap();
    // 600 tap pairs encode over the 4096-byte device budget.
    let mut actions = Vec::new();
    for _ in 0..600 {
        actions.push(StoredAction::KeyDown(0x04));
        actions.push(StoredAction::KeyUp(0x04));
    }
    store
        .update_macro(&SavedMacro {
            id: macro_id,
            name: "big".to_string(),
            repeat: StoredRepeat::Times(1),
            actions,
        })
        .unwrap();
    set_bindings(
        &mut store,
        profile_id,
        vec![binding(
            StoredLayer::Normal,
            0,
            macro_id,
            StoredRepeat::Times(1),
        )],
    );
    assert!(matches!(
        store.compile_profile(profile_id).unwrap_err(),
        StoreError::InvalidData(_)
    ));
    cleanup(&dir);
}
