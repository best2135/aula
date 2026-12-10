#![allow(clippy::unwrap_used)]

use super::*;
use crate::Action;

fn blank_keymap() -> Keymap {
    Keymap {
        entries: [KeyAction::Disabled; MATRIX_ENTRIES],
    }
}

fn tap_macro(name: &str, usage: u8) -> Macro {
    Macro::new(
        name,
        Repeat::Times(1),
        vec![Action::KeyDown { usage }, Action::KeyUp { usage }],
    )
    .unwrap()
}

fn binding(layer: Layer, led_index: usize, macro_index: usize, repeat: Repeat) -> MacroBindingSpec {
    MacroBindingSpec {
        layer,
        led_index,
        macro_index,
        repeat,
    }
}

#[test]
fn empty_bindings_leave_keymaps_and_buffer_empty() {
    let normal = blank_keymap();
    let fn_layer = blank_keymap();
    let macros = [tap_macro("never bound", 0x04)];
    let out = compile_macro_bindings(&normal, &fn_layer, &[], &macros).unwrap();
    assert_eq!(out.normal, normal);
    assert_eq!(out.fn_layer, fn_layer);
    assert_eq!(out.buffer, Vec::<u8>::new());
    assert_eq!(out.assigned_macro_indices, Vec::<usize>::new());
}

#[test]
fn empty_bindings_with_no_macros_at_all() {
    let out = compile_macro_bindings(&blank_keymap(), &blank_keymap(), &[], &[]).unwrap();
    assert!(out.buffer.is_empty());
    assert!(out.assigned_macro_indices.is_empty());
}

#[test]
fn unbound_macros_are_excluded_from_the_buffer() {
    let macros = [tap_macro("unbound", 0x04), tap_macro("bound", 0x05)];
    let bindings = [binding(Layer::Normal, 3, 1, Repeat::Times(2))];
    let out = compile_macro_bindings(&blank_keymap(), &blank_keymap(), &bindings, &macros).unwrap();
    assert_eq!(out.assigned_macro_indices, vec![1]);
    assert_eq!(
        out.buffer,
        encode_macro_buffer(&[macros[1].clone()]).unwrap()
    );
    // The only bound macro is buffer ID 1, stored as ID - 1 = 0
    // in byte 3 of the matrix entry (section 4).
    assert_eq!(
        out.normal.entries[3],
        KeyAction::Macro {
            mode: 1,
            count: 2,
            buffer_id_minus_one: 0,
        }
    );
    assert_eq!(out.normal.entries[3].to_bytes(), [0x03, 0x01, 0x02, 0x00]);
    assert_eq!(out.fn_layer, blank_keymap());
}

#[test]
fn shared_macro_reuses_one_buffer_id_across_layers() {
    let macros = [tap_macro("shared", 0x04), tap_macro("unbound", 0x05)];
    let bindings = [
        binding(Layer::Normal, 7, 0, Repeat::Times(3)),
        binding(Layer::Fn, 7, 0, Repeat::UntilReleased),
    ];
    let out = compile_macro_bindings(&blank_keymap(), &blank_keymap(), &bindings, &macros).unwrap();
    assert_eq!(out.assigned_macro_indices, vec![0]);
    assert_eq!(
        out.buffer,
        encode_macro_buffer(&[macros[0].clone()]).unwrap()
    );
    // Same LED index on both layers is not a duplicate; both
    // entries point at buffer ID 1 but carry their own binding
    // repeat (section 3 rows for Times and UntilReleased).
    assert_eq!(
        out.normal.entries[7],
        KeyAction::Macro {
            mode: 1,
            count: 3,
            buffer_id_minus_one: 0,
        }
    );
    assert_eq!(
        out.fn_layer.entries[7],
        KeyAction::Macro {
            mode: 2,
            count: 1,
            buffer_id_minus_one: 0,
        }
    );
}

#[test]
fn assignment_follows_layer_then_key_order_not_input_order() {
    let macros = [
        tap_macro("m0", 0x04),
        tap_macro("m1", 0x05),
        tap_macro("m2", 0x06),
        tap_macro("m3", 0x07),
    ];
    // Deliberately reversed OEM order: Fn entries first, and
    // higher LED indices before lower ones within each layer.
    let bindings = [
        binding(Layer::Fn, 2, 3, Repeat::Unset),
        binding(Layer::Normal, 10, 2, Repeat::UntilAnyKeyPressed),
        binding(Layer::Fn, 1, 1, Repeat::UntilReleased),
        binding(Layer::Normal, 5, 0, Repeat::Times(4)),
    ];
    let expected_order = [
        binding(Layer::Normal, 5, 0, Repeat::Times(4)),
        binding(Layer::Normal, 10, 2, Repeat::UntilAnyKeyPressed),
        binding(Layer::Fn, 1, 1, Repeat::UntilReleased),
        binding(Layer::Fn, 2, 3, Repeat::Unset),
    ];
    let out = compile_macro_bindings(&blank_keymap(), &blank_keymap(), &bindings, &macros).unwrap();
    let reversed =
        compile_macro_bindings(&blank_keymap(), &blank_keymap(), &expected_order, &macros).unwrap();
    assert_eq!(out, reversed);
    // First-seen assignment in OEM order: Normal 5, Normal 10,
    // Fn 1, Fn 2 (section 2 assignment order).
    assert_eq!(out.assigned_macro_indices, vec![0, 2, 1, 3]);
    let assigned = [
        macros[0].clone(),
        macros[2].clone(),
        macros[1].clone(),
        macros[3].clone(),
    ];
    assert_eq!(out.buffer, encode_macro_buffer(&assigned).unwrap());
    assert_eq!(
        out.normal.entries[5],
        KeyAction::Macro {
            mode: 1,
            count: 4,
            buffer_id_minus_one: 0,
        }
    );
    assert_eq!(
        out.normal.entries[10],
        KeyAction::Macro {
            mode: 4,
            count: 1,
            buffer_id_minus_one: 1,
        }
    );
    assert_eq!(
        out.fn_layer.entries[1],
        KeyAction::Macro {
            mode: 2,
            count: 1,
            buffer_id_minus_one: 2,
        }
    );
    assert_eq!(
        out.fn_layer.entries[2],
        KeyAction::Macro {
            mode: 0,
            count: 1,
            buffer_id_minus_one: 3,
        }
    );
}

#[test]
fn unbound_entries_and_other_layer_are_left_untouched() {
    let mut normal = blank_keymap();
    normal.entries[1] = KeyAction::keyboard(0x04);
    normal.entries[9] = KeyAction::keyboard(0x1e);
    let macros = [tap_macro("bound", 0x05)];
    let bindings = [binding(Layer::Normal, 9, 0, Repeat::Times(1))];
    let out = compile_macro_bindings(&normal, &blank_keymap(), &bindings, &macros).unwrap();
    assert_eq!(out.normal.entries[1], KeyAction::keyboard(0x04));
    assert_eq!(
        out.normal.entries[9],
        KeyAction::Macro {
            mode: 1,
            count: 1,
            buffer_id_minus_one: 0,
        }
    );
    assert_eq!(out.fn_layer, blank_keymap());
}

#[test]
fn duplicate_binding_on_one_layer_is_rejected() {
    let macros = [tap_macro("a", 0x04), tap_macro("b", 0x05)];
    let bindings = [
        binding(Layer::Normal, 5, 0, Repeat::Times(1)),
        binding(Layer::Normal, 5, 1, Repeat::Times(2)),
    ];
    assert_eq!(
        compile_macro_bindings(&blank_keymap(), &blank_keymap(), &bindings, &macros),
        Err(MacroCompileError::DuplicateBinding {
            layer: Layer::Normal,
            led_index: 5,
        })
    );
    let fn_bindings = [
        binding(Layer::Fn, 5, 0, Repeat::Times(1)),
        binding(Layer::Fn, 5, 0, Repeat::Times(1)),
    ];
    assert_eq!(
        compile_macro_bindings(&blank_keymap(), &blank_keymap(), &fn_bindings, &macros),
        Err(MacroCompileError::DuplicateBinding {
            layer: Layer::Fn,
            led_index: 5,
        })
    );
}

#[test]
fn out_of_range_led_index_is_rejected() {
    let macros = [tap_macro("a", 0x04)];
    let bindings = [binding(Layer::Fn, MATRIX_ENTRIES, 0, Repeat::Times(1))];
    assert_eq!(
        compile_macro_bindings(&blank_keymap(), &blank_keymap(), &bindings, &macros),
        Err(MacroCompileError::LedIndexOutOfRange(MATRIX_ENTRIES))
    );
}

#[test]
fn out_of_range_macro_index_is_rejected() {
    let macros = [tap_macro("a", 0x04)];
    let bindings = [binding(Layer::Normal, 0, macros.len(), Repeat::Times(1))];
    assert_eq!(
        compile_macro_bindings(&blank_keymap(), &blank_keymap(), &bindings, &macros),
        Err(MacroCompileError::MacroIndexOutOfRange(1))
    );
    // With no macros at all, even index 0 is out of range.
    let bindings = [binding(Layer::Normal, 0, 0, Repeat::Times(1))];
    assert_eq!(
        compile_macro_bindings(&blank_keymap(), &blank_keymap(), &bindings, &[]),
        Err(MacroCompileError::MacroIndexOutOfRange(0))
    );
}

#[test]
fn zero_loop_count_repeat_is_rejected() {
    let macros = [tap_macro("a", 0x04)];
    let bindings = [binding(Layer::Normal, 0, 0, Repeat::Times(0))];
    assert_eq!(
        compile_macro_bindings(&blank_keymap(), &blank_keymap(), &bindings, &macros),
        Err(MacroCompileError::InvalidRepeat(MacroError::ZeroLoopCount))
    );
}

#[test]
fn buffer_over_the_budget_propagates_as_encode_error() {
    // 600 tap pairs encode to 4800 event bytes plus the record
    // and directory, over the 4096-byte budget (section 2.1).
    let mut actions = Vec::new();
    for _ in 0..600 {
        actions.push(Action::KeyDown { usage: 0x04 });
        actions.push(Action::KeyUp { usage: 0x04 });
    }
    let big = Macro::new("big", Repeat::Times(1), actions).unwrap();
    let macros = [big];
    let bindings = [binding(Layer::Normal, 0, 0, Repeat::Times(1))];
    let err =
        compile_macro_bindings(&blank_keymap(), &blank_keymap(), &bindings, &macros).unwrap_err();
    assert!(
        matches!(
            err,
            MacroCompileError::Encode(MacroError::BufferTooLarge(_))
        ),
        "expected Encode(BufferTooLarge), got {err:?}"
    );
}

#[test]
fn too_many_distinct_macros_propagates_as_encode_error() {
    // The directory holds 100 macros (section 2); binding 101
    // distinct macros fails in the encoder.
    let macros: Vec<Macro> = (0..101)
        .map(|i| tap_macro(&format!("m{i}"), 0x04))
        .collect();
    let bindings: Vec<MacroBindingSpec> = (0..101)
        .map(|i| binding(Layer::Normal, i, i, Repeat::Times(1)))
        .collect();
    assert_eq!(
        compile_macro_bindings(&blank_keymap(), &blank_keymap(), &bindings, &macros),
        Err(MacroCompileError::Encode(MacroError::TooManyMacros(101)))
    );
}

#[test]
fn errors_implement_display_and_error() {
    let cases = [
        (MacroCompileError::LedIndexOutOfRange(MATRIX_ENTRIES), "126"),
        (MacroCompileError::MacroIndexOutOfRange(3), "3"),
        (
            MacroCompileError::DuplicateBinding {
                layer: Layer::Fn,
                led_index: 9,
            },
            "9",
        ),
        (
            MacroCompileError::InvalidRepeat(MacroError::ZeroLoopCount),
            "ZeroLoopCount",
        ),
        (
            MacroCompileError::Encode(MacroError::TooManyMacros(101)),
            "101",
        ),
    ];
    for (err, needle) in cases {
        let text = err.to_string();
        assert!(
            text.contains(needle),
            "display {text:?} should mention {needle:?}"
        );
        let as_error: &dyn std::error::Error = &err;
        assert!(as_error.source().is_none());
    }
}
