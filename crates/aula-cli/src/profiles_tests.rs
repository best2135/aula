#![allow(clippy::unwrap_used)]

use super::*;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

use aula_store::KeyMacroBinding;
use aula_store::MacroId;
use aula_store::StoredLayer;
use aula_store::StoredRepeat;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn test_dir(label: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "aula-cli-profiles-test-{}-{label}-{n}",
        std::process::id()
    ));
    let _removed = fs::remove_dir_all(&dir);
    dir
}

fn cleanup(dir: &Path) {
    let _removed = fs::remove_dir_all(dir);
}

fn open(dir: &Path) -> Store {
    Store::open(dir.to_path_buf()).unwrap()
}

#[test]
fn resolve_dir_passes_an_explicit_dir_through() {
    let dir = test_dir("resolve-explicit");
    assert_eq!(resolve_dir(Some(dir.clone())).unwrap(), dir);
}

#[test]
fn list_marks_only_the_active_profile() {
    let dir = test_dir("list");
    let mut store = open(&dir);
    let created = store.create_profile("Second").unwrap();
    assert_eq!(store.settings().active_profile, ProfileId(1));

    let lines = format_profile_list(&store);
    assert_eq!(
        lines,
        vec!["* 1 Default".to_string(), format!("  {created} Second")]
    );

    cleanup(&dir);
}

#[test]
fn summary_shows_lighting_led_fields_and_binding_count() {
    let dir = test_dir("summary");
    let mut store = open(&dir);

    let text = format_profile_summary(&store, ProfileId(1)).unwrap();
    assert!(text.contains("id: 1\n"), "{text}");
    assert!(text.contains("name: Default\n"), "{text}");
    assert!(text.contains("lighting: onboard\n"), "{text}");
    assert!(text.contains("led mode: Windmill (15)\n"), "{text}");
    assert!(text.contains("sleep: 60s (raw 2)\n"), "{text}");
    assert!(text.contains("debounce: stage 3 (raw 2)\n"), "{text}");
    assert!(text.contains("macro bindings: 0"), "{text}");

    let macro_id = store.create_macro("Tap A").unwrap();
    let mut profile = store.profile(ProfileId(1)).unwrap().clone();
    profile.macro_bindings.push(KeyMacroBinding {
        layer: StoredLayer::Normal,
        led_index: 4,
        macro_id,
        repeat: StoredRepeat::Times(1),
    });
    store.update_profile(&profile).unwrap();

    let text = format_profile_summary(&store, ProfileId(1)).unwrap();
    assert!(text.contains("macro bindings: 1"), "{text}");
    assert!(format_profile_summary(&store, ProfileId(999)).is_err());
    assert_eq!(macro_id, MacroId(1));

    cleanup(&dir);
}

#[test]
fn create_profile_saves_and_rejects_empty_names() {
    let dir = test_dir("create");
    let mut store = open(&dir);

    let id = create_profile(&mut store, "Mine").unwrap();
    assert_eq!(id, ProfileId(2));
    assert!(create_profile(&mut store, "   ").is_err());

    let reopened = open(&dir);
    assert_eq!(reopened.list_profiles(), vec![ProfileId(1), ProfileId(2)]);
    assert_eq!(reopened.profile(id).unwrap().name, "Mine");

    cleanup(&dir);
}

#[test]
fn export_and_import_round_trip_with_a_fresh_id() {
    let source_dir = test_dir("export-source");
    let mut source = open(&source_dir);
    let created = create_profile(&mut source, "Portable").unwrap();

    let json = export_profile(&source, created).unwrap();
    assert!(json.contains("\"schema_version\": 1"), "{json}");
    assert!(json.contains("\"name\": \"Portable\""), "{json}");
    assert!(export_profile(&source, ProfileId(999)).is_err());

    let target_dir = test_dir("import-target");
    let mut target = open(&target_dir);
    // Claim ID 2 in the target first so the fresh import ID differs.
    assert_eq!(create_profile(&mut target, "Existing").unwrap(), created);
    let imported = import_profile(&mut target, &json).unwrap();
    assert_ne!(imported, created);
    assert!(import_profile(&mut target, "not json").is_err());

    let reopened = open(&target_dir);
    assert_eq!(reopened.profile(imported).unwrap().name, "Portable");
    assert_eq!(reopened.list_profiles().len(), 3);

    cleanup(&source_dir);
    cleanup(&target_dir);
}

#[test]
fn run_drives_create_show_list_export_and_import() {
    let dir = test_dir("run");
    let export_path = dir.join("exported.json");
    // The store directory must exist for the export file path; the
    // first run creates it, so write the import file afterwards.

    run(Some(dir.clone()), ProfileCommand::List).unwrap();
    run(Some(dir.clone()), ProfileCommand::Show { id: 1 }).unwrap();
    assert!(run(Some(dir.clone()), ProfileCommand::Show { id: 999 }).is_err());

    run(
        Some(dir.clone()),
        ProfileCommand::Create {
            name: "Via Run".to_string(),
        },
    )
    .unwrap();
    assert_eq!(open(&dir).list_profiles().len(), 2);

    run(
        Some(dir.clone()),
        ProfileCommand::Export {
            id: 2,
            out: Some(export_path.clone()),
        },
    )
    .unwrap();
    let exported = fs::read_to_string(&export_path).unwrap();
    assert!(exported.contains("\"name\": \"Via Run\""), "{exported}");

    let import_dir = test_dir("run-import");
    run(
        Some(import_dir.clone()),
        ProfileCommand::Import {
            path: export_path.clone(),
        },
    )
    .unwrap();
    let imported_store = open(&import_dir);
    assert_eq!(imported_store.list_profiles().len(), 2);
    assert!(
        imported_store
            .list_profiles()
            .iter()
            .any(|id| imported_store.profile(*id).unwrap().name == "Via Run")
    );

    let missing = test_dir("run-missing").join("nope.json");
    assert!(run(Some(dir.clone()), ProfileCommand::Import { path: missing },).is_err());

    cleanup(&dir);
    cleanup(&import_dir);
}
