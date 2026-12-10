//! What each key does: the working keymap for both layers, and the
//! translation from a key pressed on the computer to a keymap entry.
//!
//! Edits stay here until they are written to the keyboard. The working
//! copy starts from the F75 factory keymap, so "remapped" means
//! "different from the factory default".

use aula_proto::{ActionCategory, F75_ANSI, KeyAction, Keymap, Layer, Repeat, f75_default_keymap};

use crate::macros::KeymapFix;
use rune::{Key, KeyEvent, TextEdit};

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;

/// HID modifier bits for the left-hand modifiers.
const CTRL: u8 = 0x01;
const SHIFT: u8 = 0x02;
const ALT: u8 = 0x04;
const WIN: u8 = 0x08;

#[derive(Clone, Debug)]
pub enum KeysEvent {
    Layer(Layer),
    /// Start or stop listening for the next key pressed on the computer.
    Listen(bool),
    /// Give the selected key this action.
    Assign(KeyAction),
    /// Put a key back to its factory action.
    Revert(Layer, u8),
    Category(ActionCategory),
}

/// Where the keymap the panel starts from came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Not read yet: the F75 factory keymap.
    Factory,
    /// Read from the connected keyboard.
    Keyboard,
    /// The read failed; still on the factory keymap.
    ReadFailed(String),
}

pub struct Keys {
    pub layer: Layer,
    /// Working keymaps, `[normal, fn]`, indexed by LED.
    maps: [Keymap; 2],
    /// What the keyboard holds, as far as the app knows: the last
    /// read, or the factory keymap before one.
    stored: [Keymap; 2],
    defaults: [Keymap; 2],
    pub source: Source,
    pub listening: bool,
    pub query: TextEdit,
    pub category: ActionCategory,
}

impl Default for Keys {
    fn default() -> Self {
        let defaults = [
            f75_default_keymap(Layer::Normal),
            f75_default_keymap(Layer::Fn),
        ];
        Keys {
            layer: Layer::Normal,
            maps: defaults,
            stored: defaults,
            defaults,
            source: Source::Factory,
            listening: false,
            query: TextEdit::new(""),
            category: ActionCategory::Keyboard,
        }
    }
}

fn slot(layer: Layer) -> usize {
    match layer {
        Layer::Normal => 0,
        Layer::Fn => 1,
    }
}

impl Keys {
    pub fn action(&self, layer: Layer, led: u8) -> KeyAction {
        self.maps[slot(layer)]
            .get(usize::from(led))
            .copied()
            .unwrap_or(KeyAction::Disabled)
    }

    pub fn factory(&self, layer: Layer, led: u8) -> KeyAction {
        self.defaults[slot(layer)]
            .get(usize::from(led))
            .copied()
            .unwrap_or(KeyAction::Disabled)
    }

    pub fn is_remapped(&self, layer: Layer, led: u8) -> bool {
        self.action(layer, led) != self.factory(layer, led)
    }

    /// Every changed key on both layers, as `(layer, layout index)`, in
    /// layout order.
    pub fn remapped(&self) -> Vec<(Layer, usize)> {
        [Layer::Normal, Layer::Fn]
            .into_iter()
            .flat_map(|layer| {
                F75_ANSI
                    .keys
                    .iter()
                    .enumerate()
                    .filter(move |(_, k)| self.is_remapped(layer, k.led))
                    .map(move |(i, _)| (layer, i))
            })
            .collect()
    }

    /// Whether the working keymap differs from what the keyboard holds.
    pub fn has_edits(&self) -> bool {
        self.maps != self.stored
    }

    /// A keymap layer read from the keyboard. It replaces the working
    /// copy only while that copy has no edits, so a slow read never
    /// throws away changes made meanwhile.
    pub fn loaded(&mut self, layer: Layer, read: Result<Keymap, String>) {
        match read {
            Ok(map) => {
                let i = slot(layer);
                if self.maps[i] == self.stored[i] {
                    self.maps[i] = map;
                }
                self.stored[i] = map;
                self.source = Source::Keyboard;
            }
            Err(e) => self.source = Source::ReadFailed(e),
        }
    }

    /// Points `led` on `layer` at macro `index`, as the keyboard stores
    /// a macro binding.
    pub fn bind_macro(&mut self, layer: Layer, led: u8, index: usize, repeat: Repeat) {
        let (mode, count) = repeat.hardware_mode_count();
        let action = KeyAction::Macro {
            mode,
            count,
            buffer_id_minus_one: index as u8,
        };
        self.maps[slot(layer)].set(usize::from(led), action);
    }

    /// The keys that run macro `index`, as `(layer, layout index)`.
    pub fn macro_keys(&self, index: usize) -> Vec<(Layer, usize)> {
        [Layer::Normal, Layer::Fn]
            .into_iter()
            .flat_map(|layer| {
                F75_ANSI
                    .keys
                    .iter()
                    .enumerate()
                    .filter(move |(_, k)| {
                        matches!(self.action(layer, k.led),
                            KeyAction::Macro { buffer_id_minus_one, .. }
                                if usize::from(buffer_id_minus_one) == index)
                    })
                    .map(move |(i, _)| (layer, i))
            })
            .collect()
    }

    /// Keeps macro bindings pointing at the right macro after the
    /// macro list changes.
    pub fn fix_macros(&mut self, fix: KeymapFix) {
        for layer in [Layer::Normal, Layer::Fn] {
            for key in F75_ANSI.keys {
                let KeyAction::Macro {
                    buffer_id_minus_one: id,
                    ..
                } = self.action(layer, key.led)
                else {
                    continue;
                };
                let id = usize::from(id);
                match fix {
                    KeymapFix::Removed(gone) if id == gone => {
                        let factory = self.factory(layer, key.led);
                        self.maps[slot(layer)].set(usize::from(key.led), factory);
                    }
                    KeymapFix::Removed(gone) if id > gone => {
                        let KeyAction::Macro { mode, count, .. } = self.action(layer, key.led)
                        else {
                            continue;
                        };
                        let action = KeyAction::Macro {
                            mode,
                            count,
                            buffer_id_minus_one: (id - 1) as u8,
                        };
                        self.maps[slot(layer)].set(usize::from(key.led), action);
                    }
                    KeymapFix::Repeat(target, repeat) if id == target => {
                        self.bind_macro(layer, key.led, id, repeat);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Applies one event. `selected` is the layout index of the key the
    /// board has selected.
    pub fn step(&mut self, event: KeysEvent, selected: Option<usize>) {
        match event {
            KeysEvent::Layer(layer) => self.layer = layer,
            KeysEvent::Listen(on) => self.listening = on && selected.is_some(),
            KeysEvent::Assign(action) => {
                if let Some(key) = selected.and_then(|i| F75_ANSI.keys.get(i)) {
                    self.maps[slot(self.layer)].set(usize::from(key.led), action);
                }
                self.listening = false;
            }
            KeysEvent::Revert(layer, led) => {
                let factory = self.factory(layer, led);
                self.maps[slot(layer)].set(usize::from(led), factory);
            }
            KeysEvent::Category(c) => self.category = c,
        }
    }
}

/// The HID usage a character key types on a US layout, unshifted, and
/// whether it needed Shift.
fn char_usage(c: char) -> Option<(u8, bool)> {
    const SHIFTED: &str = "!@#$%^&*()";
    if c.is_ascii_lowercase() {
        return Some((0x04 + (c as u8 - b'a'), false));
    }
    if c.is_ascii_uppercase() {
        return Some((0x04 + (c as u8 - b'A'), true));
    }
    if let Some(d) = c.to_digit(10) {
        return Some((if d == 0 { 0x27 } else { 0x1d + d as u8 }, false));
    }
    if let Some(i) = SHIFTED.find(c) {
        return Some((if i == 9 { 0x27 } else { 0x1e + i as u8 }, true));
    }
    let (usage, shift) = match c {
        ' ' => (0x2c, false),
        '-' => (0x2d, false),
        '_' => (0x2d, true),
        '=' => (0x2e, false),
        '+' => (0x2e, true),
        '[' => (0x2f, false),
        '{' => (0x2f, true),
        ']' => (0x30, false),
        '}' => (0x30, true),
        '\\' => (0x31, false),
        '|' => (0x31, true),
        ';' => (0x33, false),
        ':' => (0x33, true),
        '\'' => (0x34, false),
        '"' => (0x34, true),
        '`' => (0x35, false),
        '~' => (0x35, true),
        ',' => (0x36, false),
        '<' => (0x36, true),
        '.' => (0x37, false),
        '>' => (0x37, true),
        '/' => (0x38, false),
        '?' => (0x38, true),
        _ => return None,
    };
    Some((usage, shift))
}

fn named_usage(key: &Key) -> Option<u8> {
    Some(match key {
        Key::Enter => 0x28,
        Key::Escape => 0x29,
        Key::Backspace => 0x2a,
        Key::Tab => 0x2b,
        Key::CapsLock => 0x39,
        Key::Function(n @ 1..=12) => 0x3a + n - 1,
        Key::Function(n @ 13..=24) => 0x68 + n - 13,
        Key::PrintScreen => 0x46,
        Key::ScrollLock => 0x47,
        Key::Pause => 0x48,
        Key::Insert => 0x49,
        Key::Home => 0x4a,
        Key::PageUp => 0x4b,
        Key::Delete => 0x4c,
        Key::End => 0x4d,
        Key::PageDown => 0x4e,
        Key::Right => 0x4f,
        Key::Left => 0x50,
        Key::Down => 0x51,
        Key::Up => 0x52,
        Key::ContextMenu => 0x65,
        _ => return None,
    })
}

/// The keymap entry for a key pressed on the computer, with the
/// modifiers held, or `None` for a key the F75 cannot send.
pub fn action_for_press(ev: &KeyEvent) -> Option<KeyAction> {
    let (usage, typed_shift) = match &ev.key {
        Key::Text(s) => {
            let mut chars = s.chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            char_usage(c)?
        }
        Key::Command(c) => char_usage(*c)?,
        other => (named_usage(other)?, false),
    };
    let m = ev.mods;
    let mut modifiers = 0;
    if m.ctrl {
        modifiers |= CTRL;
    }
    if m.shift || typed_shift {
        modifiers |= SHIFT;
    }
    if m.alt {
        modifiers |= ALT;
    }
    if m.logo {
        modifiers |= WIN;
    }
    Some(KeyAction::keyboard_with_modifiers(modifiers, usage))
}
