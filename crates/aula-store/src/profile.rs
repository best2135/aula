use std::collections::BTreeMap;
use std::fmt;

use aula_proto::ColorTable;
use aula_proto::ColorTableError;
use aula_proto::EffectSlot;
use aula_proto::KeyAction;
use aula_proto::Keymap;
use aula_proto::KeymapError;
use aula_proto::LED_BLOCK_LEN;
use aula_proto::LED_FOOTER;
use aula_proto::LedBlock;
use aula_proto::LedError;
use aula_proto::MATRIX_ENTRIES;
use aula_proto::OFF_CUSTOM;
use aula_proto::OFF_MODE;
use aula_proto::OFF_SLEEP;
use aula_proto::OFF_SLOTS;
use aula_proto::RGB_COLORS_PER_PALETTE;
use aula_proto::RGB_PALETTES;
use aula_proto::RGB_TABLE_TRAILER;
use aula_proto::Rgb;
use aula_proto::RgbTable;
use aula_proto::RgbTableError;
use aula_proto::SleepTimer;
use serde::Deserialize;
use serde::Serialize;

/// Identifier of a stored profile, assigned by the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProfileId(pub u64);

impl fmt::Display for ProfileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Identifier of a saved macro, assigned by the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MacroId(pub u64);

impl fmt::Display for MacroId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Which keymap layer a macro binding applies to.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd, Default, Serialize, Deserialize,
)]
pub enum StoredLayer {
    #[default]
    Normal,
    Fn,
}

impl StoredLayer {
    pub fn to_proto(self) -> aula_proto::Layer {
        match self {
            StoredLayer::Normal => aula_proto::Layer::Normal,
            StoredLayer::Fn => aula_proto::Layer::Fn,
        }
    }

    pub fn from_proto(layer: aula_proto::Layer) -> Self {
        match layer {
            aula_proto::Layer::Normal => StoredLayer::Normal,
            aula_proto::Layer::Fn => StoredLayer::Fn,
        }
    }
}

impl From<StoredLayer> for aula_proto::Layer {
    fn from(layer: StoredLayer) -> Self {
        layer.to_proto()
    }
}

impl From<aula_proto::Layer> for StoredLayer {
    fn from(layer: aula_proto::Layer) -> Self {
        StoredLayer::from_proto(layer)
    }
}

/// How a saved macro repeats. Mirrors `aula_proto::Repeat`
/// losslessly, including hardware modes this crate does not name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
pub enum StoredRepeat {
    Times(u8),
    UntilReleased,
    UntilAnyKeyPressed,
    Unset,
    Other(u8),
}

impl Default for StoredRepeat {
    /// Cycle once, matching `aula_proto::Repeat::default`.
    fn default() -> Self {
        StoredRepeat::Times(1)
    }
}

impl StoredRepeat {
    pub fn to_proto(self) -> aula_proto::Repeat {
        match self {
            StoredRepeat::Times(n) => aula_proto::Repeat::Times(n),
            StoredRepeat::UntilReleased => aula_proto::Repeat::UntilReleased,
            StoredRepeat::UntilAnyKeyPressed => aula_proto::Repeat::UntilAnyKeyPressed,
            StoredRepeat::Unset => aula_proto::Repeat::Unset,
            StoredRepeat::Other(mode) => aula_proto::Repeat::Other(mode),
        }
    }

    pub fn from_proto(repeat: aula_proto::Repeat) -> Self {
        match repeat {
            aula_proto::Repeat::Times(n) => StoredRepeat::Times(n),
            aula_proto::Repeat::UntilReleased => StoredRepeat::UntilReleased,
            aula_proto::Repeat::UntilAnyKeyPressed => StoredRepeat::UntilAnyKeyPressed,
            aula_proto::Repeat::Unset => StoredRepeat::Unset,
            aula_proto::Repeat::Other(mode) => StoredRepeat::Other(mode),
        }
    }
}

impl From<StoredRepeat> for aula_proto::Repeat {
    fn from(repeat: StoredRepeat) -> Self {
        repeat.to_proto()
    }
}

impl From<aula_proto::Repeat> for StoredRepeat {
    fn from(repeat: aula_proto::Repeat) -> Self {
        StoredRepeat::from_proto(repeat)
    }
}

/// One software-lighting parameter value.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum StoredParamValue {
    Float(f32),
    Int(i64),
    Bool(bool),
    Color([u8; 3]),
}

/// How a profile drives lighting: a software effect rendered by the
/// app, or the keyboard's own onboard effect from its LED block.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum LightingMode {
    Software {
        effect_id: String,
        params: BTreeMap<String, StoredParamValue>,
        brightness: f32,
        gamma: f32,
    },
    #[default]
    Onboard,
}

/// A key in one layer bound to a saved macro.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyMacroBinding {
    pub layer: StoredLayer,
    pub led_index: u8,
    pub macro_id: MacroId,
    pub repeat: StoredRepeat,
}

/// One stored profile. The device blocks are kept as compact
/// lowercase hex strings so the JSON stays self-describing; the
/// typed accessors parse and encode them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: ProfileId,
    pub name: String,
    pub lighting_mode: LightingMode,
    pub led_block_hex: String,
    pub normal_layer_hex: String,
    pub fn_layer_hex: String,
    pub colors_hex: String,
    pub palette_hex: String,
    pub macro_bindings: Vec<KeyMacroBinding>,
}

impl Profile {
    /// A profile with zeroed device blocks: an off LED block with
    /// the correct footer, disabled entries in both layers, black
    /// colors and a zeroed palette table. Lighting starts onboard.
    pub fn blank(id: ProfileId, name: impl Into<String>) -> Self {
        let led = LedBlock {
            header: [0; OFF_CUSTOM],
            custom_flag: 0,
            mode: aula_proto::Effect::Off,
            mid_before_sleep: [0; OFF_SLEEP - OFF_MODE - 1],
            sleep: SleepTimer::Off,
            mid_after_sleep: [0; OFF_SLOTS - OFF_SLEEP - 1],
            slots: [EffectSlot::default(); aula_proto::EFFECT_SLOTS],
            tail: [0; LED_BLOCK_LEN - OFF_SLOTS - aula_proto::EFFECT_SLOTS * 2 - 2],
            footer: LED_FOOTER,
        };
        let mut profile = Profile {
            id,
            name: name.into(),
            lighting_mode: LightingMode::Onboard,
            led_block_hex: String::new(),
            normal_layer_hex: String::new(),
            fn_layer_hex: String::new(),
            colors_hex: String::new(),
            palette_hex: String::new(),
            macro_bindings: Vec::new(),
        };
        profile.set_led_block(&led);
        profile.set_normal_layer(&Keymap {
            entries: [KeyAction::Disabled; MATRIX_ENTRIES],
        });
        profile.set_fn_layer(&Keymap {
            entries: [KeyAction::Disabled; MATRIX_ENTRIES],
        });
        profile.set_colors(&ColorTable {
            colors: [Rgb::default(); MATRIX_ENTRIES],
        });
        profile.set_palette(&RgbTable {
            palettes: [[Rgb::default(); RGB_COLORS_PER_PALETTE]; RGB_PALETTES],
            trailer: [0; RGB_TABLE_TRAILER],
        });
        profile
    }

    /// A profile built from typed device blocks, stored as hex
    /// blobs. Lighting starts at the default (onboard) and no keys
    /// are bound to macros.
    pub fn from_device_blocks(
        id: ProfileId,
        name: impl Into<String>,
        led: &LedBlock,
        normal: &Keymap,
        fn_layer: &Keymap,
        colors: &ColorTable,
        palette: &RgbTable,
    ) -> Self {
        let mut profile = Profile {
            id,
            name: name.into(),
            lighting_mode: LightingMode::default(),
            led_block_hex: String::new(),
            normal_layer_hex: String::new(),
            fn_layer_hex: String::new(),
            colors_hex: String::new(),
            palette_hex: String::new(),
            macro_bindings: Vec::new(),
        };
        profile.set_led_block(led);
        profile.set_normal_layer(normal);
        profile.set_fn_layer(fn_layer);
        profile.set_colors(colors);
        profile.set_palette(palette);
        profile
    }

    /// A profile seeded with the confirmed F75 factory defaults:
    /// the readback LED block, both keymap layers, per-key colors
    /// and the RGB palette table.
    pub fn f75_default(id: ProfileId, name: impl Into<String>) -> Self {
        Profile::from_device_blocks(
            id,
            name,
            &aula_proto::f75_default_led_block(),
            &aula_proto::f75_default_normal_layer(),
            &aula_proto::f75_default_fn_layer(),
            &aula_proto::f75_default_color_table(),
            &aula_proto::f75_default_rgb_table(),
        )
    }

    /// Resets one key to its F75 factory action and removes any
    /// macro binding on it. Returns `Ok(false)` when `led_index`
    /// is outside the matrix, leaving the profile unchanged.
    pub fn reset_key(&mut self, layer: StoredLayer, led_index: usize) -> Result<bool, KeymapError> {
        let Some(action) = aula_proto::f75_default_action(layer.to_proto(), led_index) else {
            return Ok(false);
        };
        match layer {
            StoredLayer::Normal => {
                let mut keymap = self.normal_layer()?;
                keymap.entries[led_index] = action;
                self.set_normal_layer(&keymap);
            }
            StoredLayer::Fn => {
                let mut keymap = self.fn_layer()?;
                keymap.entries[led_index] = action;
                self.set_fn_layer(&keymap);
            }
        }
        self.macro_bindings.retain(|binding| {
            !(binding.layer == layer && usize::from(binding.led_index) == led_index)
        });
        Ok(true)
    }

    /// Resets one layer to its F75 factory keymap and removes
    /// every macro binding on that layer.
    pub fn reset_layer(&mut self, layer: StoredLayer) {
        let keymap = aula_proto::f75_default_keymap(layer.to_proto());
        match layer {
            StoredLayer::Normal => self.set_normal_layer(&keymap),
            StoredLayer::Fn => self.set_fn_layer(&keymap),
        }
        self.macro_bindings.retain(|binding| binding.layer != layer);
    }

    pub fn led_block(&self) -> Result<LedBlock, LedError> {
        match decode_hex(&self.led_block_hex) {
            Some(bytes) => LedBlock::parse(&bytes),
            None => Err(LedError::Length(self.led_block_hex.len() / 2)),
        }
    }

    pub fn set_led_block(&mut self, block: &LedBlock) {
        self.led_block_hex = encode_hex(&block.encode());
    }

    pub fn normal_layer(&self) -> Result<Keymap, KeymapError> {
        match decode_hex(&self.normal_layer_hex) {
            Some(bytes) => Keymap::parse(&bytes),
            None => Err(KeymapError::Length(self.normal_layer_hex.len() / 2)),
        }
    }

    pub fn set_normal_layer(&mut self, layer: &Keymap) {
        self.normal_layer_hex = encode_hex(&layer.encode());
    }

    pub fn fn_layer(&self) -> Result<Keymap, KeymapError> {
        match decode_hex(&self.fn_layer_hex) {
            Some(bytes) => Keymap::parse(&bytes),
            None => Err(KeymapError::Length(self.fn_layer_hex.len() / 2)),
        }
    }

    pub fn set_fn_layer(&mut self, layer: &Keymap) {
        self.fn_layer_hex = encode_hex(&layer.encode());
    }

    pub fn colors(&self) -> Result<ColorTable, ColorTableError> {
        match decode_hex(&self.colors_hex) {
            Some(bytes) => ColorTable::parse(&bytes),
            None => Err(ColorTableError::Length(self.colors_hex.len() / 2)),
        }
    }

    pub fn set_colors(&mut self, colors: &ColorTable) {
        self.colors_hex = encode_hex(&colors.encode());
    }

    pub fn palette(&self) -> Result<RgbTable, RgbTableError> {
        match decode_hex(&self.palette_hex) {
            Some(bytes) => RgbTable::parse(&bytes),
            None => Err(RgbTableError::Length(self.palette_hex.len() / 2)),
        }
    }

    pub fn set_palette(&mut self, palette: &RgbTable) {
        self.palette_hex = encode_hex(&palette.encode());
    }

    /// Checks that every hex block parses to its typed structure
    /// (including the LED block footer). Used at the store boundary
    /// so a corrupt file or import is rejected with the block named.
    pub(crate) fn validate_blobs(&self) -> Result<(), String> {
        self.led_block().map_err(|e| format!("led block: {e:?}"))?;
        self.normal_layer()
            .map_err(|e| format!("normal layer: {e:?}"))?;
        self.fn_layer().map_err(|e| format!("fn layer: {e:?}"))?;
        self.colors().map_err(|e| format!("colors: {e:?}"))?;
        self.palette().map_err(|e| format!("palette: {e:?}"))?;
        Ok(())
    }
}

/// Compact lowercase hex, two digits per byte.
fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(hex_digit(byte >> 4));
        out.push(hex_digit(byte & 0x0f));
    }
    out
}

fn hex_digit(nibble: u8) -> char {
    match nibble {
        0..=9 => char::from(b'0' + nibble),
        _ => char::from(b'a' + nibble - 10),
    }
}

/// Parses hex (either case); `None` for odd length or bad digits.
fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i < bytes.len() {
        let hi = hex_value(bytes[i])?;
        let lo = hex_value(bytes[i + 1])?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Some(out)
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod tests;
