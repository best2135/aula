use crate::lighting::Rgb;
use crate::packet::Command;
use crate::packet::Packet;
use crate::transfer::get_request;
use crate::transfer::write_packets;

/// Byte offset of the debounce value in the LED settings block.
pub const OFF_DEBOUNCE: usize = 0x03;
/// Byte offset of the custom flag in the LED settings block.
pub const OFF_CUSTOM: usize = 0x09;
/// Byte offset of the lighting mode in the LED settings block.
pub const OFF_MODE: usize = 0x0a;
/// Byte offset of the `StartGp` byte in the LED settings block.
pub const OFF_START_GP: usize = 0x0b;
/// Byte offset of the check+combo value in the LED settings block.
pub const OFF_COMBO: usize = 0x16;
/// Byte offset of the sleep timer in the LED settings block.
pub const OFF_SLEEP: usize = 0x18;
/// Byte offset of the constant separator before the effect slots.
pub const OFF_SEPARATOR: usize = 0x38;
/// Byte offset of the first effect slot in the LED settings block.
pub const OFF_SLOTS: usize = 0x3a;
/// Constant `ff ff` separator written before the effect slots.
pub const SLOT_SEPARATOR: [u8; 2] = [0xff, 0xff];
/// Highest slot brightness the source UI offers.
pub const MAX_BRIGHTNESS: u8 = 9;
/// Highest slot speed the source UI offers.
pub const MAX_SPEED: u8 = 4;
/// Highest slot color index: 7 is multicolor.
pub const MAX_COLOR_INDEX: u8 = 7;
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

    /// The effect stored in slot `i`, if `i` names a slot.
    pub fn for_slot(i: usize) -> Option<Self> {
        match i {
            0 => Some(Effect::Static),
            1 => Some(Effect::Breathing),
            2 => Some(Effect::Rainbow),
            3 => Some(Effect::FlashAway),
            4 => Some(Effect::Raindrops),
            5 => Some(Effect::RainbowWheel),
            6 => Some(Effect::Ripples),
            7 => Some(Effect::TwinklingStars),
            8 => Some(Effect::Shadow),
            9 => Some(Effect::Snake),
            10 => Some(Effect::NeonStream),
            11 => Some(Effect::Reactive),
            12 => Some(Effect::SineWave),
            13 => Some(Effect::Scanning),
            14 => Some(Effect::Windmill),
            15 => Some(Effect::ColorWaterfall),
            16 => Some(Effect::Blossom),
            17 => Some(Effect::Storm),
            18 => Some(Effect::Custom),
            _ => None,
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

/// The sleep timer (LED block byte `0x18`): the F75 choices plus off.
///
/// The named variants are the F75 rows' `SleepUI` list (60..=1200 s);
/// raw hardware value is seconds / 30. Raw 0 is off (the OEM builder
/// writes 0 when its off flag is set). [`SleepTimer::Other`] preserves
/// any other raw byte (for example 1, the 30 s entry only the parser
/// defaults for rows without a sleep list offer) so a round-trip stays
/// byte-identical.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SleepTimer {
    /// Sleep off: raw value 0.
    #[default]
    Off,
    Sec60,
    Sec90,
    Sec120,
    Sec180,
    Sec240,
    Sec300,
    Sec600,
    Sec900,
    Sec1200,
    /// A raw value this crate does not name as an F75 choice.
    Other(u8),
}

impl SleepTimer {
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            0 => SleepTimer::Off,
            2 => SleepTimer::Sec60,
            3 => SleepTimer::Sec90,
            4 => SleepTimer::Sec120,
            6 => SleepTimer::Sec180,
            8 => SleepTimer::Sec240,
            10 => SleepTimer::Sec300,
            20 => SleepTimer::Sec600,
            30 => SleepTimer::Sec900,
            40 => SleepTimer::Sec1200,
            raw => SleepTimer::Other(raw),
        }
    }

    /// The F75 choice for `seconds`, or off for 0. `None` when the F75
    /// UI does not offer that many seconds.
    pub fn from_seconds(seconds: u16) -> Option<Self> {
        match seconds {
            0 => Some(SleepTimer::Off),
            60 => Some(SleepTimer::Sec60),
            90 => Some(SleepTimer::Sec90),
            120 => Some(SleepTimer::Sec120),
            180 => Some(SleepTimer::Sec180),
            240 => Some(SleepTimer::Sec240),
            300 => Some(SleepTimer::Sec300),
            600 => Some(SleepTimer::Sec600),
            900 => Some(SleepTimer::Sec900),
            1200 => Some(SleepTimer::Sec1200),
            _ => None,
        }
    }

    /// Seconds for this choice. `None` for off and for unnamed raws.
    pub fn seconds(self) -> Option<u16> {
        match self {
            SleepTimer::Off | SleepTimer::Other(_) => None,
            SleepTimer::Sec60 => Some(60),
            SleepTimer::Sec90 => Some(90),
            SleepTimer::Sec120 => Some(120),
            SleepTimer::Sec180 => Some(180),
            SleepTimer::Sec240 => Some(240),
            SleepTimer::Sec300 => Some(300),
            SleepTimer::Sec600 => Some(600),
            SleepTimer::Sec900 => Some(900),
            SleepTimer::Sec1200 => Some(1200),
        }
    }

    pub fn raw(self) -> u8 {
        match self {
            SleepTimer::Off => 0,
            SleepTimer::Sec60 => 2,
            SleepTimer::Sec90 => 3,
            SleepTimer::Sec120 => 4,
            SleepTimer::Sec180 => 6,
            SleepTimer::Sec240 => 8,
            SleepTimer::Sec300 => 10,
            SleepTimer::Sec600 => 20,
            SleepTimer::Sec900 => 30,
            SleepTimer::Sec1200 => 40,
            SleepTimer::Other(raw) => raw,
        }
    }

    pub fn is_off(self) -> bool {
        self == SleepTimer::Off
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
            sleep: SleepTimer::from_raw(b[OFF_SLEEP]),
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
        b[OFF_SLEEP] = self.sleep.raw();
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

    /// The request packet that starts reading the LED block
    /// (`Command::GetLed`, sub 0).
    pub fn get_request() -> Packet {
        get_request(Command::GetLed, 0)
    }

    /// The `Command::SetLed` packet sequence (sub 0) writing this
    /// whole 128-byte block.
    pub fn set_packets(&self) -> Vec<Packet> {
        write_packets(Command::SetLed, 0, &self.encode())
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

    /// Whether the custom flag (byte `0x09`) is set. [`LedBlock::set_mode`]
    /// keeps it in step with the mode; this reads the byte as stored.
    pub fn is_custom(&self) -> bool {
        self.custom_flag != 0
    }

    /// Sets only the custom-flag byte (`0x09`): 1 when `custom`, else 0.
    /// The OEM builder derives this byte from the mode, so prefer
    /// [`LedBlock::set_mode`], which keeps the two consistent.
    pub fn set_custom_flag(&mut self, custom: bool) {
        self.custom_flag = u8::from(custom);
    }

    /// Sets only the sleep-timer byte (`0x18`).
    pub fn set_sleep(&mut self, sleep: SleepTimer) {
        self.sleep = sleep;
    }

    /// Sets the sleep timer from a seconds value the F75 UI offers
    /// (0 means off). Returns `false`, changing nothing, otherwise.
    pub fn set_sleep_seconds(&mut self, seconds: u16) -> bool {
        match SleepTimer::from_seconds(seconds) {
            Some(sleep) => {
                self.sleep = sleep;
                true
            }
            None => false,
        }
    }

    /// The stored debounce byte (`0x03`): a zero-based stage index.
    pub fn debounce_raw(&self) -> u8 {
        self.header[OFF_DEBOUNCE]
    }

    /// The debounce stage as the OEM dialog displays it: stored byte + 1.
    pub fn debounce_stage(&self) -> u16 {
        u16::from(self.debounce_raw()) + 1
    }

    /// Sets only the debounce byte (`0x03`) from a stored stage index.
    pub fn set_debounce_raw(&mut self, raw: u8) {
        self.header[OFF_DEBOUNCE] = raw;
    }

    /// Sets the debounce from a displayed stage (stored byte + 1, so
    /// 1..=256). Returns `false`, changing nothing, outside that range.
    pub fn set_debounce_stage(&mut self, stage: u16) -> bool {
        match stage.checked_sub(1).and_then(|raw| u8::try_from(raw).ok()) {
            Some(raw) => {
                self.set_debounce_raw(raw);
                true
            }
            None => false,
        }
    }

    /// Byte `0x0b`, written by the OEM builder as the `StartGp` KB.ini
    /// value (default 32) plus the settings byte after the effect
    /// index. No F75 row sets `StartGp`, so a saved OEM block holds
    /// 32 plus that byte; the combined meaning is not resolved
    /// further, so this stays a raw byte.
    pub fn start_gp(&self) -> u8 {
        self.mid_before_sleep[OFF_START_GP - OFF_MODE - 1]
    }

    /// Sets only byte `0x0b`.
    pub fn set_start_gp(&mut self, value: u8) {
        self.mid_before_sleep[OFF_START_GP - OFF_MODE - 1] = value;
    }

    /// Byte `0x16`: the value byte of the OEM check+combo settings
    /// pair. Its UI label was not resolved from the OEM disassembly,
    /// so this stays a raw byte.
    pub fn combo_value(&self) -> u8 {
        self.mid_before_sleep[OFF_COMBO - OFF_MODE - 1]
    }

    /// Sets only byte `0x16`.
    pub fn set_combo_value(&mut self, value: u8) {
        self.mid_before_sleep[OFF_COMBO - OFF_MODE - 1] = value;
    }

    /// Bytes `0x38..0x3a`: the separator stored before the effect
    /// slots. The OEM builder writes the constant `ff ff` there
    /// ([`SLOT_SEPARATOR`]); a read-back value is preserved as-is.
    pub fn slot_separator(&self) -> [u8; 2] {
        let at = OFF_SEPARATOR - OFF_SLEEP - 1;
        [self.mid_after_sleep[at], self.mid_after_sleep[at + 1]]
    }

    /// Brightness stored for `effect`'s slot, if it has one.
    pub fn slot_brightness(&self, effect: Effect) -> Option<u8> {
        self.slot(effect).map(|slot| slot.brightness)
    }

    /// Speed stored for `effect`'s slot, if it has one.
    pub fn slot_speed(&self, effect: Effect) -> Option<u8> {
        self.slot(effect).map(|slot| slot.speed)
    }

    /// Color index stored for `effect`'s slot, if it has one.
    pub fn slot_color_index(&self, effect: Effect) -> Option<u8> {
        self.slot(effect).map(|slot| slot.color_index)
    }

    /// Replaces `effect`'s whole slot. Returns `false`, changing
    /// nothing, when the effect has no slot or a field is outside the
    /// ranges the source UI offers (brightness 0..=9, speed 0..=4,
    /// color index 0..=7).
    pub fn set_slot(&mut self, effect: Effect, slot: EffectSlot) -> bool {
        if slot.brightness > MAX_BRIGHTNESS
            || slot.speed > MAX_SPEED
            || slot.color_index > MAX_COLOR_INDEX
        {
            return false;
        }
        match self.slot_mut(effect) {
            Some(stored) => {
                *stored = slot;
                true
            }
            None => false,
        }
    }

    /// Sets only `effect`'s slot brightness byte. Returns `false`,
    /// changing nothing, when the effect has no slot or `brightness`
    /// is above [`MAX_BRIGHTNESS`].
    pub fn set_slot_brightness(&mut self, effect: Effect, brightness: u8) -> bool {
        if brightness > MAX_BRIGHTNESS {
            return false;
        }
        match self.slot_mut(effect) {
            Some(slot) => {
                slot.brightness = brightness;
                true
            }
            None => false,
        }
    }

    /// Sets only the speed nibble of `effect`'s slot. Returns `false`,
    /// changing nothing, when the effect has no slot or `speed` is
    /// above [`MAX_SPEED`].
    pub fn set_slot_speed(&mut self, effect: Effect, speed: u8) -> bool {
        if speed > MAX_SPEED {
            return false;
        }
        match self.slot_mut(effect) {
            Some(slot) => {
                slot.speed = speed;
                true
            }
            None => false,
        }
    }

    /// Sets only the color nibble of `effect`'s slot. Returns `false`,
    /// changing nothing, when the effect has no slot or `color_index`
    /// is above [`MAX_COLOR_INDEX`].
    pub fn set_slot_color_index(&mut self, effect: Effect, color_index: u8) -> bool {
        if color_index > MAX_COLOR_INDEX {
            return false;
        }
        match self.slot_mut(effect) {
            Some(slot) => {
                slot.color_index = color_index;
                true
            }
            None => false,
        }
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

    /// The request packet that starts reading the RGB table
    /// (`Command::GetRgbTable`, sub 0).
    pub fn get_request() -> Packet {
        get_request(Command::GetRgbTable, 0)
    }

    /// The `Command::SetRgbTable` packet sequence (sub 0) writing
    /// this whole 490-byte table (35 packets).
    pub fn set_packets(&self) -> Vec<Packet> {
        write_packets(Command::SetRgbTable, 0, &self.encode())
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
