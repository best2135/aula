//! Pure compilation of macro bindings into patched keymaps and
//! the device macro buffer. Evidence: `docs/protocol/oem/macros.md`
//! sections 3-4. Nothing in this module performs I/O.

use std::fmt;

use crate::keymap::KeyAction;
use crate::keymap::Keymap;
use crate::keymap::Layer;
use crate::keymap::MATRIX_ENTRIES;
use crate::macros::Macro;
use crate::macros::MacroError;
use crate::macros::Repeat;
use crate::macros::encode_macro_buffer;

/// One key bound to a macro: which layer and LED entry carries the
/// type-`0x03` macro entry, which macro in the caller's slice it
/// references, and the per-binding loop setting (section 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacroBindingSpec {
    pub layer: Layer,
    pub led_index: usize,
    pub macro_index: usize,
    pub repeat: Repeat,
}

/// The result of compiling macro bindings: both layers patched,
/// the encoded device buffer, and the macro indices assigned to
/// buffer IDs in order (`assigned_macro_indices[0]` is buffer
/// ID 1, section 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledMacros {
    pub normal: Keymap,
    pub fn_layer: Keymap,
    pub buffer: Vec<u8>,
    pub assigned_macro_indices: Vec<usize>,
}

/// Why macro bindings could not be compiled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroCompileError {
    LedIndexOutOfRange(usize),
    MacroIndexOutOfRange(usize),
    DuplicateBinding { layer: Layer, led_index: usize },
    InvalidRepeat(MacroError),
    Encode(MacroError),
}

impl fmt::Display for MacroCompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            MacroCompileError::LedIndexOutOfRange(led_index) => write!(
                f,
                "LED index {led_index} out of range (matrix has {MATRIX_ENTRIES} entries)"
            ),
            MacroCompileError::MacroIndexOutOfRange(macro_index) => {
                write!(f, "macro index {macro_index} out of range")
            }
            MacroCompileError::DuplicateBinding { layer, led_index } => write!(
                f,
                "duplicate macro binding for layer {layer:?} at LED index {led_index}"
            ),
            MacroCompileError::InvalidRepeat(err) => {
                write!(f, "invalid macro repeat: {err:?}")
            }
            MacroCompileError::Encode(err) => {
                write!(f, "failed to encode macro buffer: {err:?}")
            }
        }
    }
}

impl std::error::Error for MacroCompileError {}

fn layer_rank(layer: Layer) -> u8 {
    match layer {
        Layer::Normal => 0,
        Layer::Fn => 1,
    }
}

/// Compiles macro bindings the way the OEM save build does
/// (section 2 assignment order, section 4 matrix binding):
/// bindings are processed in layer-then-key order, `Layer::Normal`
/// before `Layer::Fn`, then ascending `led_index`, regardless of
/// input order. Only macros referenced by at least one binding
/// enter the buffer; each distinct macro gets a 1-based buffer ID
/// at first encounter and later keys bound to the same macro reuse
/// it. Each bound entry is patched to a type-`0x03` macro entry
/// carrying the binding's repeat mode/count (section 3) and
/// `buffer_id - 1` (section 4).
///
/// With no bindings the buffer is empty and no macro is encoded,
/// matching the OEM sending no macro write when nothing is bound
/// (section 4). Otherwise the assigned macros are encoded in
/// buffer ID order; too many macros or a buffer over the budget
/// propagates as [`MacroCompileError::Encode`].
pub fn compile_macro_bindings(
    normal: &Keymap,
    fn_layer: &Keymap,
    bindings: &[MacroBindingSpec],
    macros: &[Macro],
) -> Result<CompiledMacros, MacroCompileError> {
    let mut seen_normal = [false; MATRIX_ENTRIES];
    let mut seen_fn = [false; MATRIX_ENTRIES];
    for binding in bindings {
        if binding.led_index >= MATRIX_ENTRIES {
            return Err(MacroCompileError::LedIndexOutOfRange(binding.led_index));
        }
        if binding.macro_index >= macros.len() {
            return Err(MacroCompileError::MacroIndexOutOfRange(binding.macro_index));
        }
        let (mode, count) = binding.repeat.hardware_mode_count();
        Repeat::from_hardware(mode, count).map_err(MacroCompileError::InvalidRepeat)?;
        let seen = match binding.layer {
            Layer::Normal => &mut seen_normal[binding.led_index],
            Layer::Fn => &mut seen_fn[binding.led_index],
        };
        if *seen {
            return Err(MacroCompileError::DuplicateBinding {
                layer: binding.layer,
                led_index: binding.led_index,
            });
        }
        *seen = true;
    }

    let mut ordered = bindings.to_vec();
    ordered.sort_by_key(|binding| (layer_rank(binding.layer), binding.led_index));

    let mut normal_out = *normal;
    let mut fn_out = *fn_layer;
    let mut assigned_macro_indices: Vec<usize> = Vec::new();
    for binding in &ordered {
        let buffer_id = match assigned_macro_indices
            .iter()
            .position(|&index| index == binding.macro_index)
        {
            Some(position) => position + 1,
            None => {
                assigned_macro_indices.push(binding.macro_index);
                assigned_macro_indices.len()
            }
        };
        let (mode, count) = binding.repeat.hardware_mode_count();
        let action = KeyAction::Macro {
            mode,
            count,
            buffer_id_minus_one: (buffer_id - 1) as u8,
        };
        match binding.layer {
            Layer::Normal => normal_out.entries[binding.led_index] = action,
            Layer::Fn => fn_out.entries[binding.led_index] = action,
        }
    }

    let buffer = if assigned_macro_indices.is_empty() {
        Vec::new()
    } else {
        let assigned_macros: Vec<Macro> = assigned_macro_indices
            .iter()
            .map(|&index| macros[index].clone())
            .collect();
        encode_macro_buffer(&assigned_macros).map_err(MacroCompileError::Encode)?
    };

    Ok(CompiledMacros {
        normal: normal_out,
        fn_layer: fn_out,
        buffer,
        assigned_macro_indices,
    })
}

#[cfg(test)]
#[path = "macro_compile_tests.rs"]
mod tests;
