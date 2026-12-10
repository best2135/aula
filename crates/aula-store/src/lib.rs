//! Local persistence for Aula profiles and macros.
//!
//! A [`Store`] keeps every [`Profile`] and [`SavedMacro`] in one JSON
//! file (`store.json`) inside a data directory, created by
//! [`Store::open`] and written back atomically by [`Store::save`].
//! Profiles store their device blocks (LED settings, both keymap
//! layers, per-key colors and the RGB palette table) as compact
//! lowercase hex strings, with typed accessors that parse them into
//! `aula-proto` structures. [`export_profile_json`] and
//! [`export_macro_json`] produce portable bundles whose macros are
//! validated through `aula-proto` on import by
//! [`import_profile_json`] and [`import_macro_json`]; imports always
//! receive fresh IDs.

mod compile;
mod io;
mod macros;
mod profile;
mod store;

pub use compile::CompiledProfile;
pub use io::MacroBundle;
pub use io::ProfileBundle;
pub use io::export_macro_json;
pub use io::export_profile_json;
pub use io::import_macro_json;
pub use io::import_profile_json;
pub use macros::SavedMacro;
pub use macros::StoredAction;
pub use macros::StoredMouseButton;
pub use profile::KeyMacroBinding;
pub use profile::LightingMode;
pub use profile::MacroId;
pub use profile::Profile;
pub use profile::ProfileId;
pub use profile::StoredLayer;
pub use profile::StoredParamValue;
pub use profile::StoredRepeat;
pub use store::AppSettings;
pub use store::SCHEMA_VERSION;
pub use store::Store;
pub use store::StoreError;
