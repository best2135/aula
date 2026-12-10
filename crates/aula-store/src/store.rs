use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use serde::Deserialize;
use serde::Serialize;

use crate::macros::SavedMacro;
use crate::profile::MacroId;
use crate::profile::Profile;
use crate::profile::ProfileId;
use crate::profile::StoredRepeat;

/// Version of the on-disk store file and of the portable bundles.
pub const SCHEMA_VERSION: u32 = 1;

const STORE_FILE: &str = "store.json";
const TEMP_FILE: &str = ".store.json.tmp";

/// App-level settings kept beside the profiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    pub active_profile: ProfileId,
    pub fps: u32,
    pub start_minimized: bool,
}

impl Default for AppSettings {
    /// No active profile yet (id 0 is never assigned), the engine's
    /// default 30 fps, and not minimized.
    fn default() -> Self {
        AppSettings {
            active_profile: ProfileId(0),
            fps: 30,
            start_minimized: false,
        }
    }
}

/// Why a store operation failed.
#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Json(serde_json::Error),
    UnsupportedVersion(u32),
    ProfileNotFound(ProfileId),
    MacroNotFound(MacroId),
    EmptyName,
    LastProfile,
    InvalidData(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io(e) => write!(f, "store io error: {e}"),
            StoreError::Json(e) => write!(f, "store json error: {e}"),
            StoreError::UnsupportedVersion(v) => {
                write!(f, "unsupported store schema version {v}")
            }
            StoreError::ProfileNotFound(id) => write!(f, "profile {id} not found"),
            StoreError::MacroNotFound(id) => write!(f, "macro {id} not found"),
            StoreError::EmptyName => write!(f, "name must not be empty"),
            StoreError::LastProfile => write!(f, "cannot delete the last profile"),
            StoreError::InvalidData(msg) => write!(f, "invalid stored data: {msg}"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StoreError::Io(e) => Some(e),
            StoreError::Json(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        StoreError::Io(error)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        StoreError::Json(error)
    }
}

/// The on-disk shape of the store file.
#[derive(Serialize, Deserialize)]
struct PersistedStore {
    schema_version: u32,
    settings: AppSettings,
    profiles: Vec<Profile>,
    macros: Vec<SavedMacro>,
    next_profile_id: u64,
    next_macro_id: u64,
}

/// All profiles and macros, persisted as one JSON file in a
/// directory. IDs are assigned from monotonically increasing
/// counters and never reused within a store.
#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    dir: PathBuf,
    settings: AppSettings,
    profiles: Vec<Profile>,
    macros: Vec<SavedMacro>,
    next_profile_id: u64,
    next_macro_id: u64,
}

impl Store {
    /// The default data directory: `$XDG_DATA_HOME/aula` when the
    /// variable is set and non-empty, else `$HOME/.local/share/aula`.
    pub fn default_dir() -> Option<PathBuf> {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg).join("aula"));
        }
        let home = std::env::var_os("HOME")?;
        if home.is_empty() {
            return None;
        }
        Some(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("aula"),
        )
    }

    /// Opens the store in `dir`, creating the directory when
    /// missing. A missing store file starts a fresh store with one
    /// default profile (saved immediately); an existing file is
    /// loaded and its schema version and contents validated.
    pub fn open(dir: PathBuf) -> Result<Store, StoreError> {
        fs::create_dir_all(&dir)?;
        let path = dir.join(STORE_FILE);
        if !path.exists() {
            let store = Store {
                dir,
                settings: AppSettings {
                    active_profile: ProfileId(1),
                    fps: 30,
                    start_minimized: false,
                },
                profiles: vec![Profile::f75_default(ProfileId(1), "Default")],
                macros: Vec::new(),
                next_profile_id: 2,
                next_macro_id: 1,
            };
            store.save()?;
            return Ok(store);
        }
        let text = fs::read_to_string(&path)?;
        let persisted: PersistedStore = serde_json::from_str(&text)?;
        if persisted.schema_version != SCHEMA_VERSION {
            return Err(StoreError::UnsupportedVersion(persisted.schema_version));
        }
        let mut store = Store {
            dir,
            settings: persisted.settings,
            profiles: persisted.profiles,
            macros: persisted.macros,
            next_profile_id: persisted.next_profile_id,
            next_macro_id: persisted.next_macro_id,
        };
        store.validate_loaded()?;
        Ok(store)
    }

    /// Writes the store to a temporary file in the store directory
    /// and atomically renames it over `store.json`.
    pub fn save(&self) -> Result<(), StoreError> {
        fs::create_dir_all(&self.dir)?;
        let persisted = PersistedStore {
            schema_version: SCHEMA_VERSION,
            settings: self.settings,
            profiles: self.profiles.clone(),
            macros: self.macros.clone(),
            next_profile_id: self.next_profile_id,
            next_macro_id: self.next_macro_id,
        };
        let text = serde_json::to_string_pretty(&persisted)?;
        let temp = self.dir.join(TEMP_FILE);
        fs::write(&temp, text)?;
        let target = self.dir.join(STORE_FILE);
        match fs::rename(&temp, &target) {
            Ok(()) => Ok(()),
            Err(error) => {
                let _removed = fs::remove_file(&temp);
                Err(StoreError::Io(error))
            }
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut AppSettings {
        &mut self.settings
    }

    // -- profiles ---------------------------------------------------

    pub fn list_profiles(&self) -> Vec<ProfileId> {
        self.profiles.iter().map(|p| p.id).collect()
    }

    pub fn profile(&self, id: ProfileId) -> Result<&Profile, StoreError> {
        self.profiles
            .iter()
            .find(|p| p.id == id)
            .ok_or(StoreError::ProfileNotFound(id))
    }

    pub fn active_profile(&self) -> Result<&Profile, StoreError> {
        self.profile(self.settings.active_profile)
    }

    pub fn set_active_profile(&mut self, id: ProfileId) -> Result<(), StoreError> {
        self.profile(id)?;
        self.settings.active_profile = id;
        Ok(())
    }

    pub fn create_profile(&mut self, name: &str) -> Result<ProfileId, StoreError> {
        let name = clean_name(name)?;
        let id = self.allocate_profile_id()?;
        self.profiles.push(Profile::f75_default(id, name));
        Ok(id)
    }

    pub fn duplicate_profile(&mut self, id: ProfileId) -> Result<ProfileId, StoreError> {
        let mut copy = self.profile(id)?.clone();
        let new_id = self.allocate_profile_id()?;
        copy.id = new_id;
        copy.name = format!("{} copy", copy.name);
        self.profiles.push(copy);
        Ok(new_id)
    }

    pub fn rename_profile(&mut self, id: ProfileId, name: &str) -> Result<(), StoreError> {
        let name = clean_name(name)?;
        let profile = self
            .profiles
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(StoreError::ProfileNotFound(id))?;
        profile.name = name;
        Ok(())
    }

    /// Replaces the stored profile with the same ID. The name must
    /// be non-empty and every device block must parse.
    pub fn update_profile(&mut self, profile: &Profile) -> Result<(), StoreError> {
        let name = clean_name(&profile.name)?;
        profile.validate_blobs().map_err(StoreError::InvalidData)?;
        let slot = self
            .profiles
            .iter_mut()
            .find(|p| p.id == profile.id)
            .ok_or(StoreError::ProfileNotFound(profile.id))?;
        let mut replacement = profile.clone();
        replacement.name = name;
        *slot = replacement;
        Ok(())
    }

    /// Deletes a profile. The last profile cannot be deleted;
    /// deleting the active profile selects the first remaining one.
    pub fn delete_profile(&mut self, id: ProfileId) -> Result<(), StoreError> {
        let position = self
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or(StoreError::ProfileNotFound(id))?;
        if self.profiles.len() == 1 {
            return Err(StoreError::LastProfile);
        }
        self.profiles.remove(position);
        if self.settings.active_profile == id
            && let Some(first) = self.profiles.first()
        {
            self.settings.active_profile = first.id;
        }
        Ok(())
    }

    // -- macros -----------------------------------------------------

    pub fn list_macros(&self) -> Vec<MacroId> {
        self.macros.iter().map(|m| m.id).collect()
    }

    pub fn get_macro(&self, id: MacroId) -> Result<&SavedMacro, StoreError> {
        self.macros
            .iter()
            .find(|m| m.id == id)
            .ok_or(StoreError::MacroNotFound(id))
    }

    /// Creates an empty macro (repeats once, no actions) and
    /// returns its fresh ID. Fill it in with [`Store::update_macro`].
    pub fn create_macro(&mut self, name: &str) -> Result<MacroId, StoreError> {
        let name = clean_name(name)?;
        let id = self.allocate_macro_id()?;
        self.macros.push(SavedMacro {
            id,
            name,
            repeat: StoredRepeat::default(),
            actions: Vec::new(),
        });
        Ok(id)
    }

    /// Replaces the stored macro with the same ID. The name must
    /// be non-empty; device-level validation happens in
    /// [`SavedMacro::to_proto`] when a macro is applied or imported.
    pub fn update_macro(&mut self, mac: &SavedMacro) -> Result<(), StoreError> {
        let name = clean_name(&mac.name)?;
        let slot = self
            .macros
            .iter_mut()
            .find(|m| m.id == mac.id)
            .ok_or(StoreError::MacroNotFound(mac.id))?;
        let mut replacement = mac.clone();
        replacement.name = name;
        *slot = replacement;
        Ok(())
    }

    pub fn rename_macro(&mut self, id: MacroId, name: &str) -> Result<(), StoreError> {
        let name = clean_name(name)?;
        let mac = self
            .macros
            .iter_mut()
            .find(|m| m.id == id)
            .ok_or(StoreError::MacroNotFound(id))?;
        mac.name = name;
        Ok(())
    }

    pub fn duplicate_macro(&mut self, id: MacroId) -> Result<MacroId, StoreError> {
        let mut copy = self.get_macro(id)?.clone();
        let new_id = self.allocate_macro_id()?;
        copy.id = new_id;
        copy.name = format!("{} copy", copy.name);
        self.macros.push(copy);
        Ok(new_id)
    }

    /// Deletes a macro and removes every binding that referenced
    /// it, in every profile.
    pub fn delete_macro(&mut self, id: MacroId) -> Result<(), StoreError> {
        let position = self
            .macros
            .iter()
            .position(|m| m.id == id)
            .ok_or(StoreError::MacroNotFound(id))?;
        self.macros.remove(position);
        for profile in &mut self.profiles {
            profile.macro_bindings.retain(|b| b.macro_id != id);
        }
        Ok(())
    }

    // -- crate-internal helpers for import --------------------------

    pub(crate) fn allocate_profile_id(&mut self) -> Result<ProfileId, StoreError> {
        let id = ProfileId(self.next_profile_id);
        self.next_profile_id = id
            .0
            .checked_add(1)
            .ok_or_else(|| StoreError::InvalidData("profile id counter overflow".to_string()))?;
        Ok(id)
    }

    pub(crate) fn allocate_macro_id(&mut self) -> Result<MacroId, StoreError> {
        let id = MacroId(self.next_macro_id);
        self.next_macro_id =
            id.0.checked_add(1)
                .ok_or_else(|| StoreError::InvalidData("macro id counter overflow".to_string()))?;
        Ok(id)
    }

    pub(crate) fn insert_profile(&mut self, profile: Profile) {
        self.profiles.push(profile);
    }

    pub(crate) fn insert_macro(&mut self, mac: SavedMacro) {
        self.macros.push(mac);
    }

    /// Validates a freshly loaded store file and lifts the ID
    /// counters past every existing ID so they can never collide.
    fn validate_loaded(&mut self) -> Result<(), StoreError> {
        if self.profiles.is_empty() {
            return Err(StoreError::InvalidData(
                "store file contains no profiles".to_string(),
            ));
        }
        let mut profile_ids = BTreeSet::new();
        for profile in &self.profiles {
            if !profile_ids.insert(profile.id) {
                return Err(StoreError::InvalidData(format!(
                    "duplicate profile id {}",
                    profile.id
                )));
            }
            profile.validate_blobs().map_err(StoreError::InvalidData)?;
        }
        let mut macro_ids = BTreeSet::new();
        for mac in &self.macros {
            if !macro_ids.insert(mac.id) {
                return Err(StoreError::InvalidData(format!(
                    "duplicate macro id {}",
                    mac.id
                )));
            }
        }
        if !profile_ids.contains(&self.settings.active_profile) {
            return Err(StoreError::InvalidData(format!(
                "active profile {} not found",
                self.settings.active_profile
            )));
        }
        for profile in &self.profiles {
            for binding in &profile.macro_bindings {
                if !macro_ids.contains(&binding.macro_id) {
                    return Err(StoreError::InvalidData(format!(
                        "profile {} binds missing macro {}",
                        profile.id, binding.macro_id
                    )));
                }
            }
        }
        let max_profile = profile_ids.iter().map(|id| id.0).max();
        let max_macro = macro_ids.iter().map(|id| id.0).max();
        self.next_profile_id = repaired_next(self.next_profile_id, max_profile)?;
        self.next_macro_id = repaired_next(self.next_macro_id, max_macro)?;
        Ok(())
    }
}

/// Trims a name for storage; empty after trimming is an error.
fn clean_name(name: &str) -> Result<String, StoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(StoreError::EmptyName);
    }
    Ok(trimmed.to_string())
}

/// The next free ID after `max_id`, never below `current`.
fn repaired_next(current: u64, max_id: Option<u64>) -> Result<u64, StoreError> {
    match max_id {
        Some(max) if current <= max => max
            .checked_add(1)
            .ok_or_else(|| StoreError::InvalidData("id counter overflow".to_string())),
        _ => Ok(current),
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
