//! Studio state as explicit modes, with one `step` transition function.
//!
//! The app shell has a few modes that must not be encoded as loose booleans:
//! which section is showing, whether a keyboard is connected, and which
//! lighting effect is playing. Each is its own enum; `Event`s are the only
//! way handlers change them (via [`Studio::step`]).

use rune::TextEdit;
use rune_kit::{ColorPicker, Hsv};

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;

/// A sidebar section. Only `Lighting` is live on the first screen; the rest
/// are present but disabled until their features land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Lighting,
    Keys,
    Macros,
    Device,
}

impl Section {
    pub const ALL: [Section; 4] = [
        Section::Lighting,
        Section::Keys,
        Section::Macros,
        Section::Device,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Lighting => "Lighting",
            Section::Keys => "Keys",
            Section::Macros => "Macros",
            Section::Device => "Device",
        }
    }

    pub fn available(self) -> bool {
        matches!(self, Section::Lighting)
    }
}

/// Whether a keyboard is reachable. The first screen has no transport yet,
/// so it starts — and stays — `NotConnected`; the `Connected` variant is
/// what the HID layer will fill in later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Connection {
    NotConnected,
    #[allow(dead_code)]
    Connected {
        model: String,
    },
}

impl Connection {
    pub fn label(&self) -> String {
        match self {
            Connection::NotConnected => "Device: not connected".to_owned(),
            Connection::Connected { model } => format!("Device: {model}"),
        }
    }
}

/// The lighting effect previewed on the placeholder keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    RainbowWave,
    SolidColor,
}

impl Effect {
    pub fn label(self) -> &'static str {
        match self {
            Effect::RainbowWave => "Rainbow wave",
            Effect::SolidColor => "Solid color",
        }
    }
}

/// Everything that can happen to the studio, from user input or the clock.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// One frame tick; the payload is seconds since start.
    Tick(f64),
    SelectSection(Section),
    PickColor(Hsv),
    SetEffect(Effect),
    PressKey(usize, usize),
}

pub struct Studio {
    pub section: Section,
    pub connection: Connection,
    pub effect: Effect,
    /// The colour picked for the solid effect (and the picker's value).
    pub accent: Hsv,
    pub accent_hex: TextEdit,
    /// Animation clock for the rainbow wave, in seconds.
    pub phase: f32,
    /// The last pressed keycap, as `(row, index in row)`; a selection, not a mode.
    pub selected_key: Option<(usize, usize)>,
}

impl Default for Studio {
    fn default() -> Self {
        let accent = Hsv::from_hex("#3366ff").unwrap_or_else(|| Hsv::new(224.0, 1.0, 1.0));
        Studio {
            section: Section::Lighting,
            connection: Connection::NotConnected,
            effect: Effect::RainbowWave,
            accent,
            accent_hex: TextEdit::new(accent.hex()),
            phase: 0.0,
            selected_key: None,
        }
    }
}

impl Studio {
    /// Apply one event. Returns whether anything changed, so `poll` can
    /// report a redraw without rebuilding an unchanged tree.
    pub fn step(&mut self, event: Event) -> bool {
        match event {
            Event::Tick(t) => {
                let phase = t as f32;
                if (phase - self.phase).abs() < f32::EPSILON {
                    return false;
                }
                self.phase = phase;
                true
            }
            Event::SelectSection(section) => {
                if !section.available() || section == self.section {
                    return false;
                }
                self.section = section;
                true
            }
            Event::PickColor(hsv) => {
                self.accent = hsv;
                ColorPicker::sync_hex(&mut self.accent_hex, hsv);
                true
            }
            Event::SetEffect(effect) => {
                if effect == self.effect {
                    return false;
                }
                self.effect = effect;
                true
            }
            Event::PressKey(row, index) => {
                self.selected_key = Some((row, index));
                true
            }
        }
    }
}
