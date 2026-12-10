use std::collections::BTreeMap;
use std::collections::BTreeSet;

use serde::Deserialize;
use serde::Serialize;

use crate::macros::SavedMacro;
use crate::profile::MacroId;
use crate::profile::Profile;
use crate::profile::ProfileId;
use crate::store::SCHEMA_VERSION;
use crate::store::Store;
use crate::store::StoreError;

/// A portable profile: the profile plus every macro it binds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProfileBundle {
    pub schema_version: u32,
    pub profile: Profile,
    pub macros: Vec<SavedMacro>,
}

/// A portable single macro.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroBundle {
    pub schema_version: u32,
    pub macro_entry: SavedMacro,
}

fn check_version(version: u32) -> Result<(), StoreError> {
    if version != SCHEMA_VERSION {
        return Err(StoreError::UnsupportedVersion(version));
    }
    Ok(())
}

/// Serializes a profile for sharing. The bundle carries the macros
/// the profile binds (each once, in first-binding order) so the
/// profile is self-contained.
pub fn export_profile_json(store: &Store, id: ProfileId) -> Result<String, StoreError> {
    let profile = store.profile(id)?;
    let mut macros = Vec::new();
    let mut seen = BTreeSet::new();
    for binding in &profile.macro_bindings {
        if seen.insert(binding.macro_id) {
            macros.push(store.get_macro(binding.macro_id)?.clone());
        }
    }
    let bundle = ProfileBundle {
        schema_version: SCHEMA_VERSION,
        profile: profile.clone(),
        macros,
    };
    Ok(serde_json::to_string_pretty(&bundle)?)
}

/// Imports a profile bundle. Everything is validated before the
/// store is touched: the schema version, the profile's device
/// blocks (sizes and the LED footer included), and every bundled
/// macro through `aula-proto`. The profile and its macros receive
/// fresh IDs and bindings are remapped to the new macro IDs, so an
/// imported profile never collides with what is already stored.
pub fn import_profile_json(store: &mut Store, json: &str) -> Result<ProfileId, StoreError> {
    let bundle: ProfileBundle = serde_json::from_str(json)?;
    check_version(bundle.schema_version)?;
    if bundle.profile.name.trim().is_empty() {
        return Err(StoreError::EmptyName);
    }
    bundle
        .profile
        .validate_blobs()
        .map_err(StoreError::InvalidData)?;
    let mut bundled_ids = BTreeSet::new();
    for mac in &bundle.macros {
        if mac.name.trim().is_empty() {
            return Err(StoreError::EmptyName);
        }
        if !bundled_ids.insert(mac.id) {
            return Err(StoreError::InvalidData(format!(
                "duplicate macro id {} in bundle",
                mac.id
            )));
        }
        mac.to_proto().map_err(|e| {
            StoreError::InvalidData(format!("macro {} failed validation: {e:?}", mac.id))
        })?;
    }
    for binding in &bundle.profile.macro_bindings {
        if !bundled_ids.contains(&binding.macro_id) {
            return Err(StoreError::InvalidData(format!(
                "profile binds macro {} that is not in the bundle",
                binding.macro_id
            )));
        }
    }
    let new_profile_id = store.allocate_profile_id()?;
    let mut id_map: BTreeMap<MacroId, MacroId> = BTreeMap::new();
    for mac in &bundle.macros {
        id_map.insert(mac.id, store.allocate_macro_id()?);
    }
    let mut imported_macros = Vec::with_capacity(bundle.macros.len());
    for mac in &bundle.macros {
        let Some(new_id) = id_map.get(&mac.id) else {
            return Err(StoreError::InvalidData(format!(
                "bundled macro {} has no fresh id",
                mac.id
            )));
        };
        let mut copy = mac.clone();
        copy.id = *new_id;
        imported_macros.push(copy);
    }
    let mut imported_profile = bundle.profile.clone();
    imported_profile.id = new_profile_id;
    for binding in &mut imported_profile.macro_bindings {
        let Some(new_id) = id_map.get(&binding.macro_id) else {
            return Err(StoreError::InvalidData(format!(
                "profile binds macro {} that is not in the bundle",
                binding.macro_id
            )));
        };
        binding.macro_id = *new_id;
    }
    for mac in imported_macros {
        store.insert_macro(mac);
    }
    store.insert_profile(imported_profile);
    Ok(new_profile_id)
}

/// Serializes one macro for sharing.
pub fn export_macro_json(store: &Store, id: MacroId) -> Result<String, StoreError> {
    let bundle = MacroBundle {
        schema_version: SCHEMA_VERSION,
        macro_entry: store.get_macro(id)?.clone(),
    };
    Ok(serde_json::to_string_pretty(&bundle)?)
}

/// Imports a macro bundle after the same validation as
/// [`import_profile_json`], under a fresh macro ID.
pub fn import_macro_json(store: &mut Store, json: &str) -> Result<MacroId, StoreError> {
    let bundle: MacroBundle = serde_json::from_str(json)?;
    check_version(bundle.schema_version)?;
    if bundle.macro_entry.name.trim().is_empty() {
        return Err(StoreError::EmptyName);
    }
    bundle.macro_entry.to_proto().map_err(|e| {
        StoreError::InvalidData(format!(
            "macro {} failed validation: {e:?}",
            bundle.macro_entry.id
        ))
    })?;
    let new_id = store.allocate_macro_id()?;
    let mut copy = bundle.macro_entry;
    copy.id = new_id;
    store.insert_macro(copy);
    Ok(new_id)
}

#[cfg(test)]
#[path = "io_tests.rs"]
mod tests;
