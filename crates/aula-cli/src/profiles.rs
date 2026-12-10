use std::path::Path;
use std::path::PathBuf;

use aula_store::LightingMode;
use aula_store::ProfileId;
use aula_store::Store;
use aula_store::export_profile_json;
use aula_store::import_profile_json;
use clap::Subcommand;

/// Local profile store subcommands (`aula profile ...`).
#[derive(Clone, Debug, PartialEq, Eq, Subcommand)]
pub enum ProfileCommand {
    /// List stored profiles. The active profile is marked with `*`.
    List,
    /// Show one stored profile's summary.
    Show {
        /// Profile ID.
        id: u64,
    },
    /// Create a new profile with the given name and save it.
    Create {
        /// Name for the new profile.
        name: String,
    },
    /// Export one profile as a portable JSON bundle.
    Export {
        /// Profile ID.
        id: u64,
        /// Write to this file instead of stdout.
        #[arg(long = "out")]
        out: Option<PathBuf>,
    },
    /// Import a profile JSON bundle from a file.
    Import {
        /// Path to the exported JSON bundle.
        path: PathBuf,
    },
}

/// Resolves the store directory: the `--dir` value when given, else
/// [`Store::default_dir`]. Errors when neither is available.
pub fn resolve_dir(dir: Option<PathBuf>) -> Result<PathBuf, String> {
    match dir {
        Some(dir) => Ok(dir),
        None => Store::default_dir().ok_or_else(|| {
            "no store directory: pass --dir <PATH> \
             (XDG_DATA_HOME and HOME are both unset)"
                .to_string()
        }),
    }
}

/// Opens the store in `dir`, or in the default directory when `dir`
/// is `None`.
pub fn open_store(dir: Option<PathBuf>) -> Result<Store, String> {
    let dir = resolve_dir(dir)?;
    Store::open(dir).map_err(|err| err.to_string())
}

/// One `* <id> <name>` line per profile, with `*` marking the
/// active profile and a blank marker for the rest.
pub fn format_profile_list(store: &Store) -> Vec<String> {
    let active = store.settings().active_profile;
    let mut lines = Vec::new();
    for id in store.list_profiles() {
        if let Ok(profile) = store.profile(id) {
            let marker = if id == active { "*" } else { " " };
            lines.push(format!("{marker} {id} {}", profile.name));
        }
    }
    lines
}

/// A short summary of one profile: name, lighting mode, the LED
/// block's mode/sleep/debounce, and the macro binding count.
pub fn format_profile_summary(store: &Store, id: ProfileId) -> Result<String, String> {
    let profile = store.profile(id).map_err(|err| err.to_string())?;
    let lighting = match &profile.lighting_mode {
        LightingMode::Onboard => "onboard".to_string(),
        LightingMode::Software { effect_id, .. } => format!("software ({effect_id})"),
    };
    let led = profile
        .led_block()
        .map_err(|err| format!("invalid LED settings block: {err:?}"))?;
    Ok(format!(
        "id: {id}\n\
         name: {}\n\
         lighting: {lighting}\n\
         led mode: {}\n\
         sleep: {}\n\
         debounce: stage {} (raw {})\n\
         macro bindings: {}",
        profile.name,
        crate::format_effect(led.mode),
        crate::format_sleep(led.sleep),
        led.debounce_stage(),
        led.debounce_raw(),
        profile.macro_bindings.len(),
    ))
}

/// Creates a blank profile (via [`Store::create_profile`]) and
/// saves the store, returning the new profile's ID.
pub fn create_profile(store: &mut Store, name: &str) -> Result<ProfileId, String> {
    let id = store.create_profile(name).map_err(|err| err.to_string())?;
    store.save().map_err(|err| err.to_string())?;
    Ok(id)
}

/// Exports one profile as a portable JSON bundle string.
pub fn export_profile(store: &Store, id: ProfileId) -> Result<String, String> {
    export_profile_json(store, id).map_err(|err| err.to_string())
}

/// Imports a profile JSON bundle into `store`, saves the store,
/// and returns the imported profile's fresh ID.
pub fn import_profile(store: &mut Store, json: &str) -> Result<ProfileId, String> {
    let id = import_profile_json(store, json).map_err(|err| err.to_string())?;
    store.save().map_err(|err| err.to_string())?;
    Ok(id)
}

fn write_output(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|err| format!("writing {} failed: {err}", path.display()))
}

/// Runs one local profile subcommand against the store in `dir`
/// (or the default store directory when `dir` is `None`).
pub fn run(dir: Option<PathBuf>, command: ProfileCommand) -> Result<(), String> {
    let mut store = open_store(dir)?;
    match command {
        ProfileCommand::List => {
            for line in format_profile_list(&store) {
                println!("{line}");
            }
            Ok(())
        }
        ProfileCommand::Show { id } => {
            let summary = format_profile_summary(&store, ProfileId(id))?;
            println!("{summary}");
            Ok(())
        }
        ProfileCommand::Create { name } => {
            let id = create_profile(&mut store, &name)?;
            println!("{id}");
            Ok(())
        }
        ProfileCommand::Export { id, out } => {
            let json = export_profile(&store, ProfileId(id))?;
            match out {
                Some(path) => {
                    write_output(&path, &json)?;
                    println!("wrote {}", path.display());
                }
                None => println!("{json}"),
            }
            Ok(())
        }
        ProfileCommand::Import { path } => {
            let json = std::fs::read_to_string(&path)
                .map_err(|err| format!("reading {} failed: {err}", path.display()))?;
            let id = import_profile(&mut store, &json)?;
            println!("{id}");
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "profiles_tests.rs"]
mod tests;
