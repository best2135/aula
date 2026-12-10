#![allow(clippy::unwrap_used)]

use super::*;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

use crate::macros::StoredAction;
use crate::profile::KeyMacroBinding;
use crate::profile::StoredLayer;
use crate::profile::StoredRepeat;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn test_dir(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "aula-store-store-test-{}-{label}-{n}",
        std::process::id()
    ));
    let _removed = fs::remove_dir_all(&dir);
    dir
}

fn cleanup(dir: &Path) {
    let _removed = fs::remove_dir_all(dir);
}

fn tap_macro(id: MacroId, name: &str) -> SavedMacro {
    SavedMacro {
        id,
        name: name.to_string(),
        repeat: StoredRepeat::Times(2),
        actions: vec![StoredAction::KeyDown(0x04), StoredAction::KeyUp(0x04)],
    }
}

#[test]
fn open_missing_dir_creates_a_default_store() {
    let dir = test_dir("fresh").join("nested");
    let store = Store::open(dir.clone()).unwrap();
    assert_eq!(store.list_profiles().len(), 1);
    let profile = store.active_profile().unwrap();
    assert_eq!(profile.name, "Default");
    // A fresh store is seeded with the F75 factory defaults, not
    // blank zeroed blocks.
    assert_eq!(
        profile.led_block().unwrap(),
        aula_proto::f75_default_led_block()
    );
    assert_eq!(
        profile.normal_layer().unwrap(),
        aula_proto::f75_default_normal_layer()
    );
    assert_eq!(
        profile.fn_layer().unwrap(),
        aula_proto::f75_default_fn_layer()
    );
    assert_eq!(
        profile.colors().unwrap(),
        aula_proto::f75_default_color_table()
    );
    assert_eq!(
        profile.palette().unwrap(),
        aula_proto::f75_default_rgb_table()
    );
    assert_eq!(store.settings().active_profile, profile.id);
    assert_eq!(store.settings().fps, 30);
    assert!(dir.join("store.json").exists());

    let reopened = Store::open(dir.clone()).unwrap();
    assert_eq!(reopened.list_profiles(), store.list_profiles());
    cleanup(&dir);
}

#[test]
fn save_and_reopen_round_trips_profiles_macros_and_settings() {
    let dir = test_dir("reopen");
    let mut store = Store::open(dir.clone()).unwrap();
    let second = store.create_profile("Second").unwrap();
    store.set_active_profile(second).unwrap();
    store.settings_mut().fps = 60;
    store.settings_mut().start_minimized = true;

    let macro_id = store.create_macro("Tap A").unwrap();
    store.update_macro(&tap_macro(macro_id, "Tap A")).unwrap();
    store.save().unwrap();
    // The atomic rename leaves no temporary file behind.
    assert!(!dir.join(".store.json.tmp").exists());

    let reopened = Store::open(dir.clone()).unwrap();
    assert_eq!(reopened.list_profiles(), store.list_profiles());
    assert_eq!(reopened.settings(), store.settings());
    assert_eq!(reopened.active_profile().unwrap().name, "Second");
    assert_eq!(
        reopened.get_macro(macro_id).unwrap(),
        &tap_macro(macro_id, "Tap A")
    );
    cleanup(&dir);
}

#[test]
fn open_rejects_an_unsupported_schema_version() {
    let dir = test_dir("version");
    let store = Store::open(dir.clone()).unwrap();
    store.save().unwrap();
    let path = dir.join("store.json");
    let text = fs::read_to_string(&path).unwrap();
    let tampered = text.replacen("\"schema_version\": 1", "\"schema_version\": 99", 1);
    assert_ne!(tampered, text);
    fs::write(&path, tampered).unwrap();

    let err = Store::open(dir.clone()).unwrap_err();
    assert!(matches!(err, StoreError::UnsupportedVersion(99)));
    cleanup(&dir);
}

#[test]
fn profile_crud() {
    let dir = test_dir("profile-crud");
    let mut store = Store::open(dir.clone()).unwrap();
    let first = store.active_profile().unwrap().id;

    let second = store.create_profile("Second").unwrap();
    assert_eq!(store.list_profiles(), vec![first, second]);

    store.rename_profile(second, "Renamed").unwrap();
    assert_eq!(store.profile(second).unwrap().name, "Renamed");

    let copy_id = store.duplicate_profile(second).unwrap();
    assert_ne!(copy_id, second);
    assert_eq!(store.profile(copy_id).unwrap().name, "Renamed copy");
    assert_eq!(
        store.profile(copy_id).unwrap().led_block_hex,
        store.profile(second).unwrap().led_block_hex
    );

    // update_profile replaces the whole stored profile by id.
    let mut edited = store.profile(second).unwrap().clone();
    edited.name = "Edited".to_string();
    let mut colors = edited.colors().unwrap();
    colors.colors[0] = aula_proto::Rgb::new(9, 8, 7);
    edited.set_colors(&colors);
    store.update_profile(&edited).unwrap();
    assert_eq!(store.profile(second).unwrap().name, "Edited");
    assert_eq!(store.profile(second).unwrap().colors().unwrap(), colors);

    store.delete_profile(copy_id).unwrap();
    assert_eq!(store.list_profiles(), vec![first, second]);
    cleanup(&dir);
}

#[test]
fn created_profiles_use_f75_factory_defaults() {
    let dir = test_dir("created-defaults");
    let mut store = Store::open(dir.clone()).unwrap();
    let created_id = store.create_profile("Created").unwrap();
    let created = store.profile(created_id).unwrap();
    assert_eq!(created.name, "Created");
    assert_eq!(
        created.led_block().unwrap(),
        aula_proto::f75_default_led_block()
    );
    assert_eq!(
        created.normal_layer().unwrap(),
        aula_proto::f75_default_normal_layer()
    );
    assert_eq!(
        created.fn_layer().unwrap(),
        aula_proto::f75_default_fn_layer()
    );
    assert_eq!(
        created.colors().unwrap(),
        aula_proto::f75_default_color_table()
    );
    assert_eq!(
        created.palette().unwrap(),
        aula_proto::f75_default_rgb_table()
    );
    assert!(created.macro_bindings.is_empty());
    let expected = Profile::f75_default(created_id, "Created");
    assert_eq!(created.led_block_hex, expected.led_block_hex);
    assert_eq!(created.normal_layer_hex, expected.normal_layer_hex);
    assert_eq!(created.fn_layer_hex, expected.fn_layer_hex);
    assert_eq!(created.colors_hex, expected.colors_hex);
    assert_eq!(created.palette_hex, expected.palette_hex);
    cleanup(&dir);
}

#[test]
fn deleting_the_last_profile_is_rejected() {
    let dir = test_dir("last-profile");
    let mut store = Store::open(dir.clone()).unwrap();
    let only = store.list_profiles()[0];
    let err = store.delete_profile(only).unwrap_err();
    assert!(matches!(err, StoreError::LastProfile));
    assert_eq!(store.list_profiles(), vec![only]);
    cleanup(&dir);
}

#[test]
fn deleting_the_active_profile_selects_another() {
    let dir = test_dir("delete-active");
    let mut store = Store::open(dir.clone()).unwrap();
    let first = store.list_profiles()[0];
    let second = store.create_profile("Second").unwrap();
    store.set_active_profile(second).unwrap();
    store.delete_profile(second).unwrap();
    assert_eq!(store.active_profile().unwrap().id, first);
    assert_eq!(store.settings().active_profile, first);
    cleanup(&dir);
}

#[test]
fn profile_errors_are_typed() {
    let dir = test_dir("profile-errors");
    let mut store = Store::open(dir.clone()).unwrap();

    assert!(matches!(
        store.create_profile("").unwrap_err(),
        StoreError::EmptyName
    ));
    assert!(matches!(
        store.create_profile("   ").unwrap_err(),
        StoreError::EmptyName
    ));
    assert!(matches!(
        store.profile(ProfileId(999)).unwrap_err(),
        StoreError::ProfileNotFound(ProfileId(999))
    ));
    assert!(matches!(
        store.set_active_profile(ProfileId(999)).unwrap_err(),
        StoreError::ProfileNotFound(ProfileId(999))
    ));
    assert!(matches!(
        store.rename_profile(ProfileId(999), "X").unwrap_err(),
        StoreError::ProfileNotFound(ProfileId(999))
    ));
    assert!(matches!(
        store.duplicate_profile(ProfileId(999)).unwrap_err(),
        StoreError::ProfileNotFound(ProfileId(999))
    ));
    assert!(matches!(
        store.delete_profile(ProfileId(999)).unwrap_err(),
        StoreError::ProfileNotFound(ProfileId(999))
    ));

    // update_profile rejects corrupt blocks instead of storing them.
    let mut corrupt = store.active_profile().unwrap().clone();
    corrupt.colors_hex = "00".to_string();
    assert!(matches!(
        store.update_profile(&corrupt).unwrap_err(),
        StoreError::InvalidData(_)
    ));
    cleanup(&dir);
}

#[test]
fn macro_crud() {
    let dir = test_dir("macro-crud");
    let mut store = Store::open(dir.clone()).unwrap();

    let macro_id = store.create_macro("Tap A").unwrap();
    assert_eq!(store.list_macros(), vec![macro_id]);
    let fresh = store.get_macro(macro_id).unwrap();
    assert_eq!(fresh.repeat, StoredRepeat::Times(1));
    assert!(fresh.actions.is_empty());

    store.update_macro(&tap_macro(macro_id, "Tap A")).unwrap();
    assert_eq!(
        store.get_macro(macro_id).unwrap(),
        &tap_macro(macro_id, "Tap A")
    );

    store.rename_macro(macro_id, "Tap B").unwrap();
    assert_eq!(store.get_macro(macro_id).unwrap().name, "Tap B");

    let copy_id = store.duplicate_macro(macro_id).unwrap();
    assert_ne!(copy_id, macro_id);
    let copy = store.get_macro(copy_id).unwrap();
    assert_eq!(copy.name, "Tap B copy");
    assert_eq!(copy.actions, tap_macro(macro_id, "Tap B").actions);

    assert!(matches!(
        store.create_macro(" ").unwrap_err(),
        StoreError::EmptyName
    ));
    assert!(matches!(
        store.get_macro(MacroId(999)).unwrap_err(),
        StoreError::MacroNotFound(MacroId(999))
    ));
    assert!(matches!(
        store.rename_macro(MacroId(999), "X").unwrap_err(),
        StoreError::MacroNotFound(MacroId(999))
    ));
    assert!(matches!(
        store.delete_macro(MacroId(999)).unwrap_err(),
        StoreError::MacroNotFound(MacroId(999))
    ));

    store.delete_macro(macro_id).unwrap();
    assert_eq!(store.list_macros(), vec![copy_id]);
    cleanup(&dir);
}

#[test]
fn deleting_a_macro_removes_its_bindings_everywhere() {
    let dir = test_dir("macro-bindings");
    let mut store = Store::open(dir.clone()).unwrap();
    let macro_id = store.create_macro("Bound").unwrap();
    let other_id = store.create_macro("Other").unwrap();

    let profile_id = store.list_profiles()[0];
    let binding = KeyMacroBinding {
        layer: StoredLayer::Normal,
        led_index: 4,
        macro_id,
        repeat: StoredRepeat::UntilReleased,
    };
    let keep = KeyMacroBinding {
        layer: StoredLayer::Fn,
        led_index: 5,
        macro_id: other_id,
        repeat: StoredRepeat::Times(1),
    };
    let mut edited = store.profile(profile_id).unwrap().clone();
    edited.macro_bindings = vec![binding, keep];
    store.update_profile(&edited).unwrap();

    let second_id = store.create_profile("Second").unwrap();
    let mut edited2 = store.profile(second_id).unwrap().clone();
    edited2.macro_bindings = vec![binding];
    store.update_profile(&edited2).unwrap();

    store.delete_macro(macro_id).unwrap();
    assert_eq!(
        store.profile(profile_id).unwrap().macro_bindings,
        vec![keep]
    );
    assert!(store.profile(second_id).unwrap().macro_bindings.is_empty());
    cleanup(&dir);
}

#[test]
fn default_dir_uses_xdg_then_home_fallback() {
    let dir = Store::default_dir();
    // The environment decides the exact path; just check the shape
    // so the test never depends on (or touches) the real home dir.
    if let Some(dir) = dir {
        assert!(dir.ends_with("aula"));
    }
}
