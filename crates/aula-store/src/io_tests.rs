#![allow(clippy::unwrap_used)]

use super::*;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

use crate::macros::StoredAction;
use crate::macros::StoredMouseButton;
use crate::profile::KeyMacroBinding;
use crate::profile::StoredLayer;
use crate::profile::StoredRepeat;
use crate::store::StoreError;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn test_dir(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "aula-store-io-test-{}-{label}-{n}",
        std::process::id()
    ));
    let _removed = fs::remove_dir_all(&dir);
    dir
}

fn cleanup(dir: &Path) {
    let _removed = fs::remove_dir_all(dir);
}

/// A store whose default profile binds one macro; returns the
/// profile ID, the bound macro ID and an unbound macro ID.
fn store_with_bound_profile(dir: &Path) -> (Store, ProfileId, MacroId, MacroId) {
    let mut store = Store::open(dir.to_path_buf()).unwrap();
    let macro_id = store.create_macro("Tap A").unwrap();
    let mut mac = store.get_macro(macro_id).unwrap().clone();
    mac.repeat = StoredRepeat::Times(2);
    mac.actions = vec![
        StoredAction::KeyDown(0x04),
        StoredAction::DelayMs(40),
        StoredAction::KeyUp(0x04),
        StoredAction::MouseDown(StoredMouseButton::Left),
        StoredAction::MouseUp(StoredMouseButton::Left),
    ];
    store.update_macro(&mac).unwrap();
    let unbound_id = store.create_macro("Unbound").unwrap();

    let profile_id = store.list_profiles()[0];
    let mut profile = store.profile(profile_id).unwrap().clone();
    profile.macro_bindings = vec![
        KeyMacroBinding {
            layer: StoredLayer::Normal,
            led_index: 0,
            macro_id,
            repeat: StoredRepeat::Times(2),
        },
        KeyMacroBinding {
            layer: StoredLayer::Fn,
            led_index: 1,
            macro_id,
            repeat: StoredRepeat::UntilAnyKeyPressed,
        },
    ];
    store.update_profile(&profile).unwrap();
    (store, profile_id, macro_id, unbound_id)
}

#[test]
fn profile_export_import_round_trips_with_fresh_ids() {
    let source_dir = test_dir("profile-source");
    let (source, profile_id, macro_id, _unbound_id) = store_with_bound_profile(&source_dir);
    let json = export_profile_json(&source, profile_id).unwrap();
    assert!(json.contains("\"schema_version\": 1"));

    // Only the bound macro travels in the bundle.
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["macros"].as_array().unwrap().len(), 1);
    assert_eq!(value["macros"][0]["id"], macro_id.0);

    let target_dir = test_dir("profile-target");
    let mut target = Store::open(target_dir.clone()).unwrap();
    // Occupy the first macro ID so the remap is observable.
    let existing = target.create_macro("Existing").unwrap();
    assert_eq!(existing, macro_id);

    let imported_id = import_profile_json(&mut target, &json).unwrap();
    assert_ne!(imported_id, profile_id);
    assert_eq!(target.list_profiles().len(), 2);

    let imported = target.profile(imported_id).unwrap();
    let original = source.profile(profile_id).unwrap();
    assert_eq!(imported.name, original.name);
    assert_eq!(imported.led_block_hex, original.led_block_hex);
    assert_eq!(imported.normal_layer_hex, original.normal_layer_hex);
    assert_eq!(imported.fn_layer_hex, original.fn_layer_hex);
    assert_eq!(imported.colors_hex, original.colors_hex);
    assert_eq!(imported.palette_hex, original.palette_hex);

    // The shared macro was imported once, under a fresh ID, and
    // both bindings now point at it with their settings intact.
    let target_macros = target.list_macros();
    assert_eq!(target_macros.len(), 2);
    assert!(
        target_macros
            .iter()
            .all(|id| target.get_macro(*id).unwrap().name != "Unbound")
    );
    let fresh_macro = target_macros
        .iter()
        .copied()
        .find(|id| *id != existing)
        .unwrap();
    assert_ne!(fresh_macro, macro_id);
    assert_eq!(imported.macro_bindings.len(), 2);
    assert!(
        imported
            .macro_bindings
            .iter()
            .all(|b| b.macro_id == fresh_macro)
    );
    assert_eq!(imported.macro_bindings[0].layer, StoredLayer::Normal);
    assert_eq!(imported.macro_bindings[1].layer, StoredLayer::Fn);
    assert_eq!(imported.macro_bindings[0].repeat, StoredRepeat::Times(2));
    assert!(target.get_macro(fresh_macro).is_ok());

    // The imported profile re-exports identically.
    let json2 = export_profile_json(&target, imported_id).unwrap();
    let bundle2: ProfileBundle = serde_json::from_str(&json2).unwrap();
    assert_eq!(bundle2.macros.len(), 1);
    assert_eq!(bundle2.macros[0].id, fresh_macro);
    assert_eq!(bundle2.profile.led_block_hex, original.led_block_hex);

    cleanup(&source_dir);
    cleanup(&target_dir);
}

#[test]
fn macro_export_import_round_trips_with_a_fresh_id() {
    let source_dir = test_dir("macro-source");
    let (source, _profile_id, macro_id, _unbound_id) = store_with_bound_profile(&source_dir);
    let json = export_macro_json(&source, macro_id).unwrap();
    assert!(json.contains("\"schema_version\": 1"));

    let target_dir = test_dir("macro-target");
    let mut target = Store::open(target_dir.clone()).unwrap();
    let existing = target.create_macro("Existing").unwrap();
    let imported_id = import_macro_json(&mut target, &json).unwrap();
    assert_ne!(imported_id, existing);
    assert_ne!(imported_id, macro_id);
    assert_eq!(
        target.get_macro(imported_id).unwrap().actions,
        source.get_macro(macro_id).unwrap().actions
    );
    assert_eq!(
        target.get_macro(imported_id).unwrap().repeat,
        source.get_macro(macro_id).unwrap().repeat
    );
    cleanup(&source_dir);
    cleanup(&target_dir);
}

#[test]
fn export_of_missing_entries_is_typed() {
    let dir = test_dir("export-missing");
    let store = Store::open(dir.clone()).unwrap();
    assert!(matches!(
        export_profile_json(&store, ProfileId(999)).unwrap_err(),
        StoreError::ProfileNotFound(ProfileId(999))
    ));
    assert!(matches!(
        export_macro_json(&store, MacroId(999)).unwrap_err(),
        StoreError::MacroNotFound(MacroId(999))
    ));
    cleanup(&dir);
}

#[test]
fn import_rejects_the_wrong_schema_version_without_changes() {
    let source_dir = test_dir("version-source");
    let (source, profile_id, macro_id, _unbound_id) = store_with_bound_profile(&source_dir);
    let profile_json = export_profile_json(&source, profile_id).unwrap().replacen(
        "\"schema_version\": 1",
        "\"schema_version\": 99",
        1,
    );
    let macro_json = export_macro_json(&source, macro_id).unwrap().replacen(
        "\"schema_version\": 1",
        "\"schema_version\": 2",
        1,
    );

    let target_dir = test_dir("version-target");
    let mut target = Store::open(target_dir.clone()).unwrap();
    assert!(matches!(
        import_profile_json(&mut target, &profile_json).unwrap_err(),
        StoreError::UnsupportedVersion(99)
    ));
    assert!(matches!(
        import_macro_json(&mut target, &macro_json).unwrap_err(),
        StoreError::UnsupportedVersion(2)
    ));
    assert_eq!(target.list_profiles().len(), 1);
    assert!(target.list_macros().is_empty());
    cleanup(&source_dir);
    cleanup(&target_dir);
}

#[test]
fn import_rejects_a_bad_led_block_footer() {
    let source_dir = test_dir("footer-source");
    let (source, profile_id, _macro_id, _unbound_id) = store_with_bound_profile(&source_dir);
    let mut value: serde_json::Value =
        serde_json::from_str(&export_profile_json(&source, profile_id).unwrap()).unwrap();
    value["profile"]["led_block_hex"] =
        serde_json::Value::String("00".repeat(aula_proto::LED_BLOCK_LEN));
    let tampered = value.to_string();

    let target_dir = test_dir("footer-target");
    let mut target = Store::open(target_dir.clone()).unwrap();
    assert!(matches!(
        import_profile_json(&mut target, &tampered).unwrap_err(),
        StoreError::InvalidData(_)
    ));
    assert_eq!(target.list_profiles().len(), 1);
    cleanup(&source_dir);
    cleanup(&target_dir);
}

#[test]
fn import_rejects_a_binding_to_a_macro_missing_from_the_bundle() {
    let source_dir = test_dir("binding-source");
    let (source, profile_id, _macro_id, _unbound_id) = store_with_bound_profile(&source_dir);
    let mut value: serde_json::Value =
        serde_json::from_str(&export_profile_json(&source, profile_id).unwrap()).unwrap();
    value["profile"]["macro_bindings"][0]["macro_id"] = serde_json::json!(999);
    let tampered = value.to_string();

    let target_dir = test_dir("binding-target");
    let mut target = Store::open(target_dir.clone()).unwrap();
    assert!(matches!(
        import_profile_json(&mut target, &tampered).unwrap_err(),
        StoreError::InvalidData(_)
    ));
    assert!(target.list_macros().is_empty());
    cleanup(&source_dir);
    cleanup(&target_dir);
}

#[test]
fn import_rejects_macros_that_fail_proto_validation() {
    let source_dir = test_dir("invalid-macro-source");
    let (source, _profile_id, macro_id, _unbound_id) = store_with_bound_profile(&source_dir);

    // Trailing delay: the protocol encoder has nowhere to put it.
    let mut value: serde_json::Value =
        serde_json::from_str(&export_macro_json(&source, macro_id).unwrap()).unwrap();
    value["macro_entry"]["actions"] = serde_json::json!([{"KeyDown": 4}, {"DelayMs": 10}]);
    let tampered = value.to_string();

    let target_dir = test_dir("invalid-macro-target");
    let mut target = Store::open(target_dir.clone()).unwrap();
    assert!(matches!(
        import_macro_json(&mut target, &tampered).unwrap_err(),
        StoreError::InvalidData(_)
    ));
    assert!(matches!(
        import_macro_json(&mut target, "not json").unwrap_err(),
        StoreError::Json(_)
    ));
    assert!(target.list_macros().is_empty());
    cleanup(&source_dir);
    cleanup(&target_dir);
}
