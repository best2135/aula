//! Confirmed F75 ANSI factory defaults and highlight keys.
//!
//! The blocks come from the read-only readback in
//! `research/f75-readback.md`; the highlight group is the OEM
//! `GaoshouKey1` list in `docs/protocol/oem/device-data.md`. Everything
//! here is pure and infallible: the typed structures are built from
//! constant entry and byte arrays, with no parsing step that could fail.

use crate::keymap::ColorTable;
use crate::keymap::KeyAction;
use crate::keymap::Keymap;
use crate::keymap::Layer;
use crate::keymap::MATRIX_ENTRIES;
use crate::layout::KeyId;
use crate::lighting::Rgb;
use crate::settings::Effect;
use crate::settings::EffectSlot;
use crate::settings::LED_FOOTER;
use crate::settings::LedBlock;
use crate::settings::RGB_COLORS_PER_PALETTE;
use crate::settings::RGB_PALETTES;
use crate::settings::RgbTable;
use crate::settings::SleepTimer;

/// Non-disabled normal-layer entries, by LED index. Every index not
/// listed here is disabled on the normal layer.
const NORMAL_ENTRIES_SPARSE: [(usize, KeyAction); 83] = [
    (0, KeyAction::keyboard(0x29)),
    (1, KeyAction::keyboard(0x35)),
    (2, KeyAction::keyboard(0x2b)),
    (3, KeyAction::keyboard(0x39)),
    (4, KeyAction::modifier_only(0x02)),
    (5, KeyAction::modifier_only(0x01)),
    (7, KeyAction::keyboard(0x1e)),
    (8, KeyAction::keyboard(0x14)),
    (9, KeyAction::keyboard(0x04)),
    (10, KeyAction::keyboard(0x1d)),
    (11, KeyAction::modifier_only(0x08)),
    (12, KeyAction::keyboard(0x3a)),
    (13, KeyAction::keyboard(0x1f)),
    (14, KeyAction::keyboard(0x1a)),
    (15, KeyAction::keyboard(0x16)),
    (16, KeyAction::keyboard(0x1b)),
    (17, KeyAction::modifier_only(0x04)),
    (18, KeyAction::keyboard(0x3b)),
    (19, KeyAction::keyboard(0x20)),
    (20, KeyAction::keyboard(0x08)),
    (21, KeyAction::keyboard(0x07)),
    (22, KeyAction::keyboard(0x06)),
    (24, KeyAction::keyboard(0x3c)),
    (25, KeyAction::keyboard(0x21)),
    (26, KeyAction::keyboard(0x15)),
    (27, KeyAction::keyboard(0x09)),
    (28, KeyAction::keyboard(0x19)),
    (30, KeyAction::keyboard(0x3d)),
    (31, KeyAction::keyboard(0x22)),
    (32, KeyAction::keyboard(0x17)),
    (33, KeyAction::keyboard(0x0a)),
    (34, KeyAction::keyboard(0x05)),
    (35, KeyAction::keyboard(0x2c)),
    (36, KeyAction::keyboard(0x3e)),
    (37, KeyAction::keyboard(0x23)),
    (38, KeyAction::keyboard(0x1c)),
    (39, KeyAction::keyboard(0x0b)),
    (40, KeyAction::keyboard(0x11)),
    (42, KeyAction::keyboard(0x3f)),
    (43, KeyAction::keyboard(0x24)),
    (44, KeyAction::keyboard(0x18)),
    (45, KeyAction::keyboard(0x0d)),
    (46, KeyAction::keyboard(0x10)),
    (48, KeyAction::keyboard(0x40)),
    (49, KeyAction::keyboard(0x25)),
    (50, KeyAction::keyboard(0x0c)),
    (51, KeyAction::keyboard(0x0e)),
    (52, KeyAction::keyboard(0x36)),
    (53, KeyAction::Fn),
    (54, KeyAction::keyboard(0x41)),
    (55, KeyAction::keyboard(0x26)),
    (56, KeyAction::keyboard(0x12)),
    (57, KeyAction::keyboard(0x0f)),
    (58, KeyAction::keyboard(0x37)),
    (59, KeyAction::modifier_only(0x10)),
    (60, KeyAction::keyboard(0x42)),
    (61, KeyAction::keyboard(0x27)),
    (62, KeyAction::keyboard(0x13)),
    (63, KeyAction::keyboard(0x33)),
    (64, KeyAction::keyboard(0x38)),
    (66, KeyAction::keyboard(0x43)),
    (67, KeyAction::keyboard(0x2d)),
    (68, KeyAction::keyboard(0x2f)),
    (69, KeyAction::keyboard(0x34)),
    (70, KeyAction::modifier_only(0x20)),
    (72, KeyAction::keyboard(0x44)),
    (73, KeyAction::keyboard(0x2e)),
    (74, KeyAction::keyboard(0x30)),
    (75, KeyAction::keyboard(0x32)),
    (76, KeyAction::keyboard(0x64)),
    (77, KeyAction::keyboard(0x50)),
    (78, KeyAction::keyboard(0x45)),
    (79, KeyAction::keyboard(0x2a)),
    (80, KeyAction::keyboard(0x31)),
    (81, KeyAction::keyboard(0x28)),
    (82, KeyAction::keyboard(0x52)),
    (83, KeyAction::keyboard(0x51)),
    (84, KeyAction::system(0x1d)),
    (85, KeyAction::keyboard(0x4c)),
    (86, KeyAction::keyboard(0x4b)),
    (87, KeyAction::keyboard(0x4e)),
    (88, KeyAction::keyboard(0x4d)),
    (89, KeyAction::keyboard(0x4f)),
];

/// Non-disabled Fn-layer entries, by LED index. Every index not listed
/// here is disabled on the Fn layer, except the Fn key itself (53),
/// which keeps its Fn entry on both layers.
const FN_ENTRIES_SPARSE: [(usize, KeyAction); 36] = [
    (0, KeyAction::system(0x04)),
    (1, KeyAction::system(0x08)),
    (2, KeyAction::lighting(0x02, 0x00, 0x00)),
    (4, KeyAction::lighting(0x00, 0x00, 0x01)),
    (7, KeyAction::system(0x05)),
    (8, KeyAction::system(0x19)),
    (11, KeyAction::system(0x01)),
    (12, KeyAction::media(0x0223)),
    (13, KeyAction::system(0x06)),
    (14, KeyAction::system(0x18)),
    (18, KeyAction::media(0x018a)),
    (19, KeyAction::system(0x07)),
    (20, KeyAction::system(0x1a)),
    (24, KeyAction::keyboard_with_modifiers(0x04, 0x2b)),
    (30, KeyAction::keyboard_with_modifiers(0x08, 0x08)),
    (33, KeyAction::system(0x0a)),
    (34, KeyAction::system(0x11)),
    (36, KeyAction::lighting(0x03, 0x02, 0x00)),
    (42, KeyAction::lighting(0x03, 0x01, 0x00)),
    (44, KeyAction::keyboard(0x46)),
    (48, KeyAction::media(0x00b6)),
    (50, KeyAction::keyboard(0x47)),
    (53, KeyAction::Fn),
    (54, KeyAction::media(0x00cd)),
    (56, KeyAction::keyboard(0x48)),
    (60, KeyAction::media(0x00b5)),
    (66, KeyAction::media(0x00e2)),
    (72, KeyAction::media(0x00ea)),
    (77, KeyAction::lighting(0x04, 0x02, 0x00)),
    (78, KeyAction::media(0x00e9)),
    (80, KeyAction::lighting(0x00, 0x00, 0x00)),
    (82, KeyAction::lighting(0x03, 0x01, 0x00)),
    (83, KeyAction::lighting(0x03, 0x02, 0x00)),
    (85, KeyAction::keyboard(0x49)),
    (88, KeyAction::keyboard(0x4a)),
    (89, KeyAction::lighting(0x04, 0x01, 0x00)),
];

const fn build_keymap_entries(sparse: &[(usize, KeyAction)]) -> [KeyAction; MATRIX_ENTRIES] {
    let mut entries = [KeyAction::Disabled; MATRIX_ENTRIES];
    let mut i = 0;
    while i < sparse.len() {
        let (led_index, action) = sparse[i];
        entries[led_index] = action;
        i += 1;
    }
    entries
}

const NORMAL_ENTRIES: [KeyAction; MATRIX_ENTRIES] = build_keymap_entries(&NORMAL_ENTRIES_SPARSE);
const FN_ENTRIES: [KeyAction; MATRIX_ENTRIES] = build_keymap_entries(&FN_ENTRIES_SPARSE);

/// LED indexes whose factory per-key color is pure blue; every other
/// entry in the factory color table is black.
const BLUE_LED_INDEXES: [usize; 9] = [0, 9, 14, 15, 21, 77, 82, 83, 89];

const fn build_default_colors() -> [Rgb; MATRIX_ENTRIES] {
    let mut colors = [Rgb::new(0, 0, 0); MATRIX_ENTRIES];
    let mut i = 0;
    while i < BLUE_LED_INDEXES.len() {
        colors[BLUE_LED_INDEXES[i]] = Rgb::new(0, 0, 0xff);
        i += 1;
    }
    colors
}

/// The factory palette held by every palette slot in the readback:
/// red, green, blue, yellow, magenta, cyan, white.
const FACTORY_PALETTE: [Rgb; RGB_COLORS_PER_PALETTE] = [
    Rgb::new(0xff, 0, 0),
    Rgb::new(0, 0xff, 0),
    Rgb::new(0, 0, 0xff),
    Rgb::new(0xff, 0xff, 0),
    Rgb::new(0xff, 0, 0xff),
    Rgb::new(0, 0xff, 0xff),
    Rgb::new(0xff, 0xff, 0xff),
];

/// The OEM `GaoshouKey1` highlight group: Esc, W, A, S, D and the four
/// arrow keys.
const GAOSHOU_KEYS: [KeyId; 9] = [
    KeyId::Esc,
    KeyId::W,
    KeyId::A,
    KeyId::S,
    KeyId::D,
    KeyId::UpArrow,
    KeyId::DownArrow,
    KeyId::LeftArrow,
    KeyId::RightArrow,
];

/// The factory normal keymap layer (matrix block 0 in the readback).
pub fn f75_default_normal_layer() -> Keymap {
    Keymap {
        entries: NORMAL_ENTRIES,
    }
}

/// The factory Fn keymap layer (matrix block 1 in the readback).
pub fn f75_default_fn_layer() -> Keymap {
    Keymap {
        entries: FN_ENTRIES,
    }
}

/// The factory keymap for `layer`.
pub fn f75_default_keymap(layer: Layer) -> Keymap {
    match layer {
        Layer::Normal => f75_default_normal_layer(),
        Layer::Fn => f75_default_fn_layer(),
    }
}

/// The factory action at `led_index` on `layer`, for single-key reset.
/// `None` when `led_index` is outside the 126-entry matrix.
pub fn f75_default_action(layer: Layer, led_index: usize) -> Option<KeyAction> {
    let entries = match layer {
        Layer::Normal => &NORMAL_ENTRIES,
        Layer::Fn => &FN_ENTRIES,
    };
    entries.get(led_index).copied()
}

/// The factory LED settings block from the readback: Windmill mode,
/// 60-second sleep, and the stored per-effect slots.
pub fn f75_default_led_block() -> LedBlock {
    LedBlock {
        header: [0x00, 0x03, 0x03, 0x02, 0x00, 0x00, 0x04, 0x04, 0x07],
        custom_flag: 0,
        mode: Effect::Windmill,
        mid_before_sleep: [
            0x20, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x02, 0x01, 0x00, 0xff,
        ],
        sleep: SleepTimer::Sec60,
        mid_after_sleep: [
            0x00, 0x01, 0x00, 0x01, 0x00, 0x03, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0xff, 0xff,
        ],
        slots: [
            EffectSlot {
                brightness: 9,
                speed: 3,
                color_index: 5,
            },
            EffectSlot {
                brightness: 4,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 5,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 8,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 9,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 0,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 8,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 9,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 9,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 9,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 8,
                speed: 3,
                color_index: 5,
            },
            EffectSlot {
                brightness: 6,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 9,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 9,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 2,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 2,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 4,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 9,
                speed: 3,
                color_index: 7,
            },
            EffectSlot {
                brightness: 9,
                speed: 3,
                color_index: 7,
            },
        ],
        tail: [
            0x09, 0x37, 0x07, 0x47, 0x07, 0x47, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44,
            0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x04, 0x09, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04,
            0x04, 0x04,
        ],
        footer: LED_FOOTER,
    }
}

/// The factory per-key color table from the readback: nine pure-blue
/// entries, the rest black.
pub fn f75_default_color_table() -> ColorTable {
    ColorTable {
        colors: build_default_colors(),
    }
}

/// The factory RGB palette table from the readback: the same rainbow
/// palette in every slot, plus the stored trailer.
pub fn f75_default_rgb_table() -> RgbTable {
    RgbTable {
        palettes: [FACTORY_PALETTE; RGB_PALETTES],
        trailer: [0x03, 0x00, 0x00, 0x00, 0x00, 0xcd, 0x01],
    }
}

/// The OEM `GaoshouKey1` highlight keys: Esc, W, A, S, D, Up, Down,
/// Left and Right.
pub fn f75_gaoshou_keys() -> &'static [KeyId] {
    &GAOSHOU_KEYS
}

#[cfg(test)]
#[path = "defaults_tests.rs"]
mod tests;
