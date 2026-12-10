//! Studio state and its one transition function.
//!
//! `step` is pure: it updates the state and returns the commands the
//! lighting engine must receive. `main.rs` hands those to [`crate::live`],
//! so nothing here touches a thread or a device.

use aula_fx::{Effect, EffectSpec, ParamKind, ParamValue, SPECS};
use aula_proto::{F75_ANSI, KeyAction, Layer, Rgb};
use rune::TextEdit;
use rune_kit::Hsv;

use crate::device::{Facts, KeyTest};
use crate::keys::{Keys, KeysEvent};
use crate::macros::{Macros, MacrosEvent, Mode};

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;

/// A top-bar tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Lighting,
    Keys,
    Macros,
    Device,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Lighting, Tab::Keys, Tab::Macros, Tab::Device];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Lighting => "Lighting",
            Tab::Keys => "Keys",
            Tab::Macros => "Macros",
            Tab::Device => "Device",
        }
    }
}

/// Where the lighting goes, as the engine last reported it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// No engine: headless snapshots and tests. The preview renders locally.
    Preview,
    /// The engine is looking for the dongle.
    Searching,
    /// Frames are reaching the keyboard.
    Live,
    /// The keyboard stopped answering, usually because it went to sleep.
    Asleep,
}

impl Link {
    pub fn label(self) -> &'static str {
        match self {
            Link::Preview => "Preview",
            Link::Searching => "Looking for keyboard",
            Link::Live => "Live on keyboard",
            Link::Asleep => "Keyboard asleep",
        }
    }
}

/// What the engine must be told after a `step`.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Effect(Effect),
    Param(&'static str, ParamValue),
    Brightness(f32),
}

#[derive(Clone, Debug)]
pub enum Event {
    /// Clock seconds since start; drives the local preview.
    Tick(f32),
    SelectTab(Tab),
    SelectEffect(usize),
    SetParam(&'static str, ParamValue),
    /// Which color parameter the picker edits.
    EditColor(&'static str),
    PickColor(Hsv),
    SetBrightness(f32),
    /// The newest frame from the engine, in layout key order.
    EngineFrame(Vec<Rgb>),
    EngineLink(Link),
    SelectKey(usize),
    Keys(KeysEvent),
    Macros(MacrosEvent),
    /// What the engine now knows about the keyboard.
    EngineFacts(Facts),
    /// A key pressed or released on the F75 itself, by HID usage.
    F75Key {
        usage: u8,
        down: bool,
    },
    ResetKeyTest,
    /// A keymap layer read from the keyboard, or why the read failed.
    KeymapRead(Layer, Box<Result<aula_proto::Keymap, String>>),
}

pub struct Studio {
    pub tab: Tab,
    pub link: Link,
    /// Index into [`SPECS`].
    pub effect_index: usize,
    /// The selected effect with its current parameter values.
    pub effect: Effect,
    pub brightness: f32,
    /// The color parameter the picker is bound to, if the effect has one.
    pub color_param: Option<&'static str>,
    pub picker: Hsv,
    pub picker_hex: TextEdit,
    /// Current color of every key, in `F75_ANSI.keys` order.
    pub colors: Vec<Rgb>,
    pub selected_key: Option<usize>,
    pub keys: Keys,
    pub macros: Macros,
    pub facts: Facts,
    pub key_test: KeyTest,
    /// Renders the preview when no engine frames arrive.
    local: aula_fx::Engine,
    local_keys: Vec<aula_fx::KeyPos>,
}

/// The effect the studio opens on.
const DEFAULT_EFFECT: &str = "aurora";

impl Default for Studio {
    fn default() -> Self {
        let effect_index = SPECS
            .iter()
            .position(|s| s.id == DEFAULT_EFFECT)
            .unwrap_or(0);
        let effect = (SPECS[effect_index].make)();
        let local_keys = F75_ANSI
            .keys
            .iter()
            .map(|k| aula_fx::KeyPos {
                usage: k.usage,
                x: k.x + k.w / 2.0,
                y: k.y + k.h / 2.0,
            })
            .collect();
        let mut s = Studio {
            tab: Tab::Lighting,
            link: Link::Preview,
            effect_index,
            effect: effect.clone(),
            brightness: 1.0,
            color_param: None,
            picker: Hsv::new(0.0, 0.0, 1.0),
            picker_hex: TextEdit::new("#ffffff"),
            colors: vec![Rgb::default(); F75_ANSI.keys.len()],
            selected_key: None,
            keys: Keys::default(),
            macros: Macros::default(),
            facts: Facts::default(),
            key_test: KeyTest::default(),
            local: aula_fx::Engine::new(effect),
            local_keys,
        };
        s.bind_picker(first_color_param(s.spec()));
        s
    }
}

fn first_color_param(spec: &EffectSpec) -> Option<&'static str> {
    spec.params
        .iter()
        .find(|p| p.kind == ParamKind::Color)
        .map(|p| p.name)
}

pub fn rgb_to_hsv(c: Rgb) -> Hsv {
    Hsv::from_srgb8([c.r, c.g, c.b])
}

pub fn hsv_to_rgb(h: Hsv) -> Rgb {
    let [r, g, b] = h.to_srgb8();
    Rgb::new(r, g, b)
}

impl Studio {
    pub fn spec(&self) -> &'static EffectSpec {
        &SPECS[self.effect_index]
    }

    pub fn param(&self, name: &str) -> Option<ParamValue> {
        self.effect.param(name)
    }

    fn bind_picker(&mut self, name: Option<&'static str>) {
        self.color_param = name;
        if let Some(ParamValue::Color(c)) = name.and_then(|n| self.effect.param(n)) {
            self.picker = rgb_to_hsv(c);
            rune_kit::ColorPicker::sync_hex(&mut self.picker_hex, self.picker);
        }
    }

    fn set_param(&mut self, name: &'static str, value: ParamValue, cmds: &mut Vec<Cmd>) {
        if self.effect.set_param(name, value) {
            self.local.set_param(name, value);
            cmds.push(Cmd::Param(name, value));
        }
    }

    /// While choosing a key for a macro, a board click binds it on the
    /// base layer, replacing any key that ran this macro before.
    fn bind_selected_macro(&mut self, key: usize) {
        let (Mode::Choosing, Some(m)) = (self.macros.mode, self.macros.selected) else {
            return;
        };
        let Some(repeat) = self.macros.current().map(|r| r.repeat) else {
            return;
        };
        for (layer, old) in self.keys.macro_keys(m) {
            let led = F75_ANSI.keys[old].led;
            self.keys.step(KeysEvent::Revert(layer, led), None);
        }
        self.keys
            .bind_macro(Layer::Normal, F75_ANSI.keys[key].led, m, repeat);
        self.macros.mode = Mode::Idle;
    }

    /// A keymap entry as the UI names it: macros by their own name.
    pub fn action_label(&self, action: KeyAction) -> String {
        match action {
            KeyAction::Macro {
                buffer_id_minus_one,
                ..
            } => self
                .macros
                .list
                .get(usize::from(buffer_id_minus_one))
                .map_or_else(|| action.display_name(), |m| m.name.clone()),
            other => other.display_name(),
        }
    }

    /// Applies one event and returns the commands for the engine.
    pub fn step(&mut self, event: Event) -> Vec<Cmd> {
        let mut cmds = Vec::new();
        match event {
            Event::Tick(t) => {
                if self.link == Link::Preview {
                    self.local.render(&self.local_keys, t, &mut self.colors);
                }
            }
            Event::SelectTab(tab) => {
                self.tab = tab;
                self.keys.listening = false;
                self.macros.mode = Mode::Idle;
            }
            Event::SelectEffect(index) => {
                if index < SPECS.len() && index != self.effect_index {
                    self.effect_index = index;
                    self.effect = (SPECS[index].make)();
                    self.local.set_effect(self.effect.clone());
                    self.bind_picker(first_color_param(&SPECS[index]));
                    cmds.push(Cmd::Effect(self.effect.clone()));
                }
            }
            Event::SetParam(name, value) => self.set_param(name, value, &mut cmds),
            Event::EditColor(name) => self.bind_picker(Some(name)),
            Event::PickColor(hsv) => {
                self.picker = hsv;
                rune_kit::ColorPicker::sync_hex(&mut self.picker_hex, hsv);
                if let Some(name) = self.color_param {
                    self.set_param(name, ParamValue::Color(hsv_to_rgb(hsv)), &mut cmds);
                }
            }
            Event::SetBrightness(v) => {
                let v = v.clamp(0.0, 1.0);
                if v != self.brightness {
                    self.brightness = v;
                    self.local.set_brightness(v);
                    cmds.push(Cmd::Brightness(v));
                }
            }
            Event::EngineFrame(colors) => {
                if colors.len() == self.colors.len() {
                    self.colors = colors;
                }
            }
            Event::EngineLink(link) => self.link = link,
            Event::SelectKey(i) => {
                if self.tab == Tab::Macros {
                    self.bind_selected_macro(i);
                } else {
                    self.selected_key = (self.selected_key != Some(i)).then_some(i);
                    self.keys.listening = false;
                }
            }
            Event::Keys(e) => self.keys.step(e, self.selected_key),
            Event::Macros(e) => {
                let fix = self.macros.step(e);
                self.keys.fix_macros(fix);
            }
            Event::EngineFacts(facts) => self.facts = facts,
            Event::F75Key { usage, down } => self.key_test.key(usage, down),
            Event::ResetKeyTest => self.key_test = KeyTest::default(),
            Event::KeymapRead(layer, read) => self.keys.loaded(layer, *read),
        }
        cmds
    }
}
