use crate::lighting::Rgb;

/// Byte offset of the custom flag in the LED settings block.
pub const OFF_CUSTOM: usize = 0x09;
/// Byte offset of the lighting mode in the LED settings block.
pub const OFF_MODE: usize = 0x0a;
/// Byte offset of the sleep timer in the LED settings block.
pub const OFF_SLEEP: usize = 0x18;
/// Byte offset of the first effect slot in the LED settings block.
pub const OFF_SLOTS: usize = 0x3a;
/// Length of the LED settings block.
pub const LED_BLOCK_LEN: usize = 128;
/// Effect slots stored in the LED settings block.
pub const EFFECT_SLOTS: usize = 19;
/// Footer magic at the end of the LED settings block.
pub const LED_FOOTER: [u8; 2] = [0x5a, 0xa5];
/// Mode byte for the custom (per-key colors) effect.
pub const MODE_CUSTOM: u8 = 21;
/// Length of the RGB palette table block.
pub const RGB_TABLE_LEN: usize = 490;
/// Palettes stored in the RGB palette table.
pub const RGB_PALETTES: usize = 23;
/// Colors in each RGB palette.
pub const RGB_COLORS_PER_PALETTE: usize = 7;
/// Trailer bytes at the end of the RGB palette table.
pub const RGB_TABLE_TRAILER: usize = 7;

/// A firmware lighting mode (LED block byte `0x0a`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Off,
    Static,
    Breathing,
    Rainbow,
    FlashAway,
    Raindrops,
    RainbowWheel,
    Ripples,
    TwinklingStars,
    Shadow,
    Snake,
    NeonStream,
    Reactive,
    SineWave,
    Scanning,
    Windmill,
    ColorWaterfall,
    Blossom,
    Storm,
    Custom,
    /// A mode byte this crate does not name.
    Other(u8),
}

impl Effect {
    pub fn from_byte(b: u8) -> Self {
        match b {
            0 => Effect::Off,
            1 => Effect::Static,
            2 => Effect::Breathing,
            3 => Effect::Rainbow,
            4 => Effect::FlashAway,
            5 => Effect::Raindrops,
            6 => Effect::RainbowWheel,
            7 => Effect::Ripples,
            8 => Effect::TwinklingStars,
            9 => Effect::Shadow,
            10 => Effect::Snake,
            11 => Effect::NeonStream,
            12 => Effect::Reactive,
            13 => Effect::SineWave,
            14 => Effect::Scanning,
            15 => Effect::Windmill,
            16 => Effect::ColorWaterfall,
            17 => Effect::Blossom,
            18 => Effect::Storm,
            21 => Effect::Custom,
            b => Effect::Other(b),
        }
    }

    pub fn byte(self) -> u8 {
        match self {
            Effect::Off => 0,
            Effect::Static => 1,
            Effect::Breathing => 2,
            Effect::Rainbow => 3,
            Effect::FlashAway => 4,
            Effect::Raindrops => 5,
            Effect::RainbowWheel => 6,
            Effect::Ripples => 7,
            Effect::TwinklingStars => 8,
            Effect::Shadow => 9,
            Effect::Snake => 10,
            Effect::NeonStream => 11,
            Effect::Reactive => 12,
            Effect::SineWave => 13,
            Effect::Scanning => 14,
            Effect::Windmill => 15,
            Effect::ColorWaterfall => 16,
            Effect::Blossom => 17,
            Effect::Storm => 18,
            Effect::Custom => MODE_CUSTOM,
            Effect::Other(b) => b,
        }
    }

    /// Index of this effect's slot in the LED block, if it has one.
    pub fn slot(self) -> Option<usize> {
        match self {
            Effect::Off => None,
            Effect::Static => Some(0),
            Effect::Breathing => Some(1),
            Effect::Rainbow => Some(2),
            Effect::FlashAway => Some(3),
            Effect::Raindrops => Some(4),
            Effect::RainbowWheel => Some(5),
            Effect::Ripples => Some(6),
            Effect::TwinklingStars => Some(7),
            Effect::Shadow => Some(8),
            Effect::Snake => Some(9),
            Effect::NeonStream => Some(10),
            Effect::Reactive => Some(11),
            Effect::SineWave => Some(12),
            Effect::Scanning => Some(13),
            Effect::Windmill => Some(14),
            Effect::ColorWaterfall => Some(15),
            Effect::Blossom => Some(16),
            Effect::Storm => Some(17),
            Effect::Custom => Some(18),
            Effect::Other(_) => None,
        }
    }

    /// Whether this effect takes a speed setting.
    pub fn supports_speed(self) -> bool {
        matches!(
            self,
            Effect::Breathing
                | Effect::Rainbow
                | Effect::FlashAway
                | Effect::Raindrops
                | Effect::RainbowWheel
                | Effect::Ripples
                | Effect::TwinklingStars
                | Effect::Snake
                | Effect::NeonStream
                | Effect::Reactive
                | Effect::SineWave
                | Effect::Windmill
                | Effect::ColorWaterfall
                | Effect::Blossom
        )
    }

    /// Whether this effect takes a palette color.
    pub fn supports_color(self) -> bool {
        matches!(
            self,
            Effect::Static
                | Effect::Breathing
                | Effect::FlashAway
                | Effect::Raindrops
                | Effect::RainbowWheel
                | Effect::Ripples
                | Effect::TwinklingStars
                | Effect::Snake
                | Effect::NeonStream
                | Effect::Reactive
                | Effect::SineWave
        )
    }

    /// Whether this effect accepts the multicolor color index (7).
    pub fn supports_multicolor(self) -> bool {
        self.supports_color()
    }

    pub fn is_custom(self) -> bool {
        self == Effect::Custom
    }
}

/// One effect slot: brightness, speed and color index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EffectSlot {
    /// Brightness byte (the source UI runs 0..=9).
    pub brightness: u8,
    /// Speed nibble (the source UI runs 0..=4).
    pub speed: u8,
    /// Palette color index 0..=6, or 7 for multicolor.
    pub color_index: u8,
}

/// Multicolor color index: no palette entry of its own.
pub const COLOR_INDEX_MULTICOLOR: u8 = 7;

impl EffectSlot {
    pub fn from_bytes(b: [u8; 2]) -> Self {
        EffectSlot {
            brightness: b[0],
            speed: b[1] >> 4,
            color_index: b[1] & 0x0f,
        }
    }

    pub fn to_bytes(self) -> [u8; 2] {
        [
            self.brightness,
            (self.speed << 4) | (self.color_index & 0x0f),
        ]
    }
}

/// The sleep timer raw value (LED block byte `0x18`): seconds / 30.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SleepTimer(pub u8);

/// `(seconds, raw)` pairs offered by the source UI.
pub const SLEEP_TABLE: [(u16, u8); 9] = [
    (60, 2),
    (90, 3),
    (120, 4),
    (180, 6),
    (240, 8),
    (300, 10),
    (600, 20),
    (900, 30),
    (1200, 40),
];

impl SleepTimer {
    pub fn from_seconds(seconds: u16) -> Option<Self> {
        SLEEP_TABLE
            .iter()
            .find(|(s, _)| *s == seconds)
            .map(|(_, raw)| SleepTimer(*raw))
    }

    /// Seconds for this raw value, if it is in the known table.
    pub fn seconds(self) -> Option<u16> {
        SLEEP_TABLE
            .iter()
            .find(|(_, raw)| *raw == self.0)
            .map(|(s, _)| *s)
    }

    pub fn raw(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedError {
    Length(usize),
    Footer([u8; 2]),
}

/// The 128-byte LED settings block, with unnamed bytes preserved verbatim
/// so a parse/encode round-trip is byte-identical.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedBlock {
    /// Bytes `0x00..0x09`, unnamed.
    pub header: [u8; OFF_CUSTOM],
    /// Byte `0x09`: 1 for Custom mode, else 0.
    pub custom_flag: u8,
    /// Byte `0x0a`: lighting mode.
    pub mode: Effect,
    /// Bytes `0x0b..0x18`, unnamed.
    pub mid_before_sleep: [u8; OFF_SLEEP - OFF_MODE - 1],
    /// Byte `0x18`: sleep timer raw value.
    pub sleep: SleepTimer,
    /// Bytes `0x19..0x3a`, unnamed.
    pub mid_after_sleep: [u8; OFF_SLOTS - OFF_SLEEP - 1],
    /// Bytes `0x3a..0x60`: per-effect brightness/speed/color slots.
    pub slots: [EffectSlot; EFFECT_SLOTS],
    /// Bytes `0x60..0x7e`, unnamed tail.
    pub tail: [u8; LED_BLOCK_LEN - OFF_SLOTS - EFFECT_SLOTS * 2 - 2],
    /// Bytes `0x7e..0x80`: footer magic `5a a5`.
    pub footer: [u8; 2],
}

impl LedBlock {
    pub fn parse(bytes: &[u8]) -> Result<Self, LedError> {
        let b: [u8; LED_BLOCK_LEN] = bytes
            .try_into()
            .map_err(|_| LedError::Length(bytes.len()))?;
        let footer = [b[LED_BLOCK_LEN - 2], b[LED_BLOCK_LEN - 1]];
        if footer != LED_FOOTER {
            return Err(LedError::Footer(footer));
        }
        let mut slots = [EffectSlot::default(); EFFECT_SLOTS];
        for (i, slot) in slots.iter_mut().enumerate() {
            let o = OFF_SLOTS + 2 * i;
            *slot = EffectSlot::from_bytes([b[o], b[o + 1]]);
        }
        let tail_start = OFF_SLOTS + EFFECT_SLOTS * 2;
        Ok(LedBlock {
            header: b[..OFF_CUSTOM].try_into().unwrap_or([0; OFF_CUSTOM]),
            custom_flag: b[OFF_CUSTOM],
            mode: Effect::from_byte(b[OFF_MODE]),
            mid_before_sleep: b[OFF_MODE + 1..OFF_SLEEP]
                .try_into()
                .unwrap_or([0; OFF_SLEEP - OFF_MODE - 1]),
            sleep: SleepTimer(b[OFF_SLEEP]),
            mid_after_sleep: b[OFF_SLEEP + 1..OFF_SLOTS]
                .try_into()
                .unwrap_or([0; OFF_SLOTS - OFF_SLEEP - 1]),
            slots,
            tail: b[tail_start..LED_BLOCK_LEN - 2]
                .try_into()
                .unwrap_or([0; LED_BLOCK_LEN - OFF_SLOTS - EFFECT_SLOTS * 2 - 2]),
            footer,
        })
    }

    pub fn encode(&self) -> [u8; LED_BLOCK_LEN] {
        let mut b = [0u8; LED_BLOCK_LEN];
        b[..OFF_CUSTOM].copy_from_slice(&self.header);
        b[OFF_CUSTOM] = self.custom_flag;
        b[OFF_MODE] = self.mode.byte();
        b[OFF_MODE + 1..OFF_SLEEP].copy_from_slice(&self.mid_before_sleep);
        b[OFF_SLEEP] = self.sleep.0;
        b[OFF_SLEEP + 1..OFF_SLOTS].copy_from_slice(&self.mid_after_sleep);
        for (i, slot) in self.slots.iter().enumerate() {
            let o = OFF_SLOTS + 2 * i;
            b[o..o + 2].copy_from_slice(&slot.to_bytes());
        }
        let tail_start = OFF_SLOTS + EFFECT_SLOTS * 2;
        b[tail_start..LED_BLOCK_LEN - 2].copy_from_slice(&self.tail);
        b[LED_BLOCK_LEN - 2..].copy_from_slice(&self.footer);
        b
    }

    /// Sets the mode and the custom flag together, as the source does.
    pub fn set_mode(&mut self, mode: Effect) {
        self.mode = mode;
        self.custom_flag = if mode.is_custom() { 1 } else { 0 };
    }

    pub fn slot(&self, effect: Effect) -> Option<&EffectSlot> {
        effect.slot().and_then(|i| self.slots.get(i))
    }

    pub fn slot_mut(&mut self, effect: Effect) -> Option<&mut EffectSlot> {
        effect.slot().and_then(move |i| self.slots.get_mut(i))
    }
}

/// The 490-byte RGB palette table: 23 palettes of 7 colors, plus a trailer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RgbTable {
    pub palettes: [[Rgb; RGB_COLORS_PER_PALETTE]; RGB_PALETTES],
    /// Final 7 bytes, unnamed and preserved verbatim.
    pub trailer: [u8; RGB_TABLE_TRAILER],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RgbTableError {
    Length(usize),
}

impl RgbTable {
    pub fn parse(bytes: &[u8]) -> Result<Self, RgbTableError> {
        let b: [u8; RGB_TABLE_LEN] = bytes
            .try_into()
            .map_err(|_| RgbTableError::Length(bytes.len()))?;
        let mut palettes = [[Rgb::default(); RGB_COLORS_PER_PALETTE]; RGB_PALETTES];
        for (p, pal) in palettes.iter_mut().enumerate() {
            for (c, color) in pal.iter_mut().enumerate() {
                let o = p * 21 + c * 3;
                *color = Rgb::new(b[o], b[o + 1], b[o + 2]);
            }
        }
        Ok(RgbTable {
            palettes,
            trailer: b[RGB_PALETTES * 21..].try_into().unwrap_or([0; 7]),
        })
    }

    pub fn encode(&self) -> [u8; RGB_TABLE_LEN] {
        let mut b = [0u8; RGB_TABLE_LEN];
        for (p, pal) in self.palettes.iter().enumerate() {
            for (c, color) in pal.iter().enumerate() {
                let o = p * 21 + c * 3;
                b[o] = color.r;
                b[o + 1] = color.g;
                b[o + 2] = color.b;
            }
        }
        b[RGB_PALETTES * 21..].copy_from_slice(&self.trailer);
        b
    }

    /// The palette for an effect slot: stored at `(slot + 1) * 21`.
    pub fn palette_for_slot(&self, slot: usize) -> Option<&[Rgb; RGB_COLORS_PER_PALETTE]> {
        self.palettes.get(slot + 1)
    }

    pub fn palette_for_slot_mut(
        &mut self,
        slot: usize,
    ) -> Option<&mut [Rgb; RGB_COLORS_PER_PALETTE]> {
        self.palettes.get_mut(slot + 1)
    }

    pub fn palette_for_effect(&self, effect: Effect) -> Option<&[Rgb; RGB_COLORS_PER_PALETTE]> {
        effect.slot().and_then(|s| self.palette_for_slot(s))
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
