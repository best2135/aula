use aula_proto::{KeyId, MouseAction};
use rune::Mods;

use super::*;

fn index_of(id: KeyId) -> usize {
    F75_ANSI.keys.iter().position(|k| k.id == id).unwrap()
}

fn press(key: Key, mods: Mods) -> Option<KeyAction> {
    action_for_press(&KeyEvent { key, mods })
}

fn text(s: &str) -> Key {
    Key::Text(s.to_owned())
}

#[test]
fn starts_on_the_factory_keymap() {
    let keys = Keys::default();
    assert!(keys.remapped().is_empty());
    let m = &F75_ANSI.keys[index_of(KeyId::M)];
    assert_eq!(keys.action(Layer::Normal, m.led), KeyAction::keyboard(0x10));
}

#[test]
fn m_can_become_p_and_go_back() {
    let mut keys = Keys::default();
    let m = index_of(KeyId::M);
    let led = F75_ANSI.keys[m].led;
    keys.step(KeysEvent::Assign(KeyAction::keyboard(0x13)), Some(m));
    assert_eq!(keys.action(Layer::Normal, led), KeyAction::keyboard(0x13));
    assert_eq!(keys.remapped(), vec![(Layer::Normal, m)]);
    keys.step(KeysEvent::Revert(Layer::Normal, led), Some(m));
    assert!(keys.remapped().is_empty());
}

#[test]
fn assigning_edits_only_the_current_layer() {
    let mut keys = Keys::default();
    let caps = index_of(KeyId::CapsLock);
    keys.step(KeysEvent::Layer(Layer::Fn), Some(caps));
    keys.step(
        KeysEvent::Assign(KeyAction::mouse(MouseAction::LeftClick)),
        Some(caps),
    );
    assert_eq!(keys.remapped(), vec![(Layer::Fn, caps)]);
}

#[test]
fn listening_needs_a_selected_key_and_ends_on_assign() {
    let mut keys = Keys::default();
    keys.step(KeysEvent::Listen(true), None);
    assert!(!keys.listening);
    keys.step(KeysEvent::Listen(true), Some(0));
    assert!(keys.listening);
    keys.step(KeysEvent::Assign(KeyAction::keyboard(0x29)), Some(0));
    assert!(!keys.listening);
}

#[test]
fn presses_translate_to_hid_entries() {
    let none = Mods::default();
    assert_eq!(press(text("p"), none), Some(KeyAction::keyboard(0x13)));
    assert_eq!(
        press(Key::Function(5), none),
        Some(KeyAction::keyboard(0x3e))
    );
    assert_eq!(
        press(Key::Function(13), none),
        Some(KeyAction::keyboard(0x68))
    );
    assert_eq!(press(Key::Left, none), Some(KeyAction::keyboard(0x50)));
    assert_eq!(press(text("é"), none), None);
}

#[test]
fn shifted_characters_keep_their_key_and_add_shift() {
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    assert_eq!(
        press(text("P"), shift),
        Some(KeyAction::keyboard_with_modifiers(0x02, 0x13))
    );
    assert_eq!(
        press(text("!"), shift),
        Some(KeyAction::keyboard_with_modifiers(0x02, 0x1e))
    );
}

#[test]
fn shortcuts_carry_their_modifiers() {
    let ctrl_shift = Mods {
        ctrl: true,
        cmd: true,
        shift: true,
        ..Mods::default()
    };
    assert_eq!(
        press(Key::Command('t'), ctrl_shift),
        Some(KeyAction::keyboard_with_modifiers(0x03, 0x17))
    );
}
