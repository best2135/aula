use aula_proto::ColorTable;
use aula_proto::Keymap;
use aula_proto::LedBlock;
use aula_proto::Macro;
use aula_proto::MacroBindingSpec;
use aula_proto::RgbTable;

use crate::profile::MacroId;
use crate::profile::ProfileId;
use crate::store::Store;
use crate::store::StoreError;

/// A stored profile compiled into typed device blocks: the LED
/// block, both keymap layers patched with macro bindings, the
/// per-key colors, the RGB palette table, and the encoded device
/// macro buffer for the bound macros.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledProfile {
    pub led: LedBlock,
    pub normal_layer: Keymap,
    pub fn_layer: Keymap,
    pub colors: ColorTable,
    pub palette: RgbTable,
    pub macro_buffer: Vec<u8>,
}

impl Store {
    /// Compiles the profile `id` into typed device blocks.
    ///
    /// Every macro binding is resolved against the stored macros
    /// (a missing macro is `StoreError::MacroNotFound`), converted
    /// through `aula-proto`, and handed to
    /// [`aula_proto::compile_macro_bindings`], which patches the
    /// bound entries in layer-then-key order and encodes only the
    /// bound macros into the buffer. Unbound stored macros never
    /// enter the buffer. Corrupt blocks, invalid macros and
    /// compile failures are `StoreError::InvalidData`.
    pub fn compile_profile(&self, id: ProfileId) -> Result<CompiledProfile, StoreError> {
        let profile = self.profile(id)?;
        let led = profile
            .led_block()
            .map_err(|e| StoreError::InvalidData(format!("led block: {e:?}")))?;
        let normal = profile
            .normal_layer()
            .map_err(|e| StoreError::InvalidData(format!("normal layer: {e:?}")))?;
        let fn_layer = profile
            .fn_layer()
            .map_err(|e| StoreError::InvalidData(format!("fn layer: {e:?}")))?;
        let colors = profile
            .colors()
            .map_err(|e| StoreError::InvalidData(format!("colors: {e:?}")))?;
        let palette = profile
            .palette()
            .map_err(|e| StoreError::InvalidData(format!("palette: {e:?}")))?;

        let mut proto_macros: Vec<Macro> = Vec::new();
        let mut macro_ids: Vec<MacroId> = Vec::new();
        let mut specs: Vec<MacroBindingSpec> = Vec::with_capacity(profile.macro_bindings.len());
        for binding in &profile.macro_bindings {
            let macro_index = match macro_ids.iter().position(|mid| *mid == binding.macro_id) {
                Some(position) => position,
                None => {
                    let saved = self.get_macro(binding.macro_id)?;
                    let proto = saved.to_proto().map_err(|e| {
                        StoreError::InvalidData(format!("macro {}: {e:?}", binding.macro_id))
                    })?;
                    macro_ids.push(binding.macro_id);
                    proto_macros.push(proto);
                    proto_macros.len() - 1
                }
            };
            specs.push(MacroBindingSpec {
                layer: binding.layer.to_proto(),
                led_index: usize::from(binding.led_index),
                macro_index,
                repeat: binding.repeat.to_proto(),
            });
        }

        let compiled =
            aula_proto::compile_macro_bindings(&normal, &fn_layer, &specs, &proto_macros)
                .map_err(|e| StoreError::InvalidData(format!("macro bindings: {e}")))?;

        Ok(CompiledProfile {
            led,
            normal_layer: compiled.normal,
            fn_layer: compiled.fn_layer,
            colors,
            palette,
            macro_buffer: compiled.buffer,
        })
    }
}

#[cfg(test)]
#[path = "compile_tests.rs"]
mod tests;
