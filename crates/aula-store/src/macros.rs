use aula_proto::Action;
use serde::Deserialize;
use serde::Serialize;

use crate::profile::MacroId;
use crate::profile::StoredRepeat;

/// A mouse button in a saved macro. Mirrors
/// `aula_proto::MouseButton`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
pub enum StoredMouseButton {
    Left,
    Right,
    Middle,
    Forward,
    Back,
}

impl StoredMouseButton {
    pub fn to_proto(self) -> aula_proto::MouseButton {
        match self {
            StoredMouseButton::Left => aula_proto::MouseButton::Left,
            StoredMouseButton::Right => aula_proto::MouseButton::Right,
            StoredMouseButton::Middle => aula_proto::MouseButton::Middle,
            StoredMouseButton::Forward => aula_proto::MouseButton::Forward,
            StoredMouseButton::Back => aula_proto::MouseButton::Back,
        }
    }

    pub fn from_proto(button: aula_proto::MouseButton) -> Self {
        match button {
            aula_proto::MouseButton::Left => StoredMouseButton::Left,
            aula_proto::MouseButton::Right => StoredMouseButton::Right,
            aula_proto::MouseButton::Middle => StoredMouseButton::Middle,
            aula_proto::MouseButton::Forward => StoredMouseButton::Forward,
            aula_proto::MouseButton::Back => StoredMouseButton::Back,
        }
    }
}

impl From<StoredMouseButton> for aula_proto::MouseButton {
    fn from(button: StoredMouseButton) -> Self {
        button.to_proto()
    }
}

impl From<aula_proto::MouseButton> for StoredMouseButton {
    fn from(button: aula_proto::MouseButton) -> Self {
        StoredMouseButton::from_proto(button)
    }
}

/// One action in a saved macro.
///
/// Modifier usages (`0xe0..=0xe7`) may be stored in `KeyDown` /
/// `KeyUp`; conversion to `aula-proto` restores them to modifier
/// actions. `RawEvent` is the fallback for protocol actions this
/// model does not name (mouse motion, wheel, undecoded wire
/// events): it keeps the code byte, the delay that preceded the
/// event, and whether it was a press (`down`). Converting a raw
/// event back yields a key or modifier press/release preceded by
/// its delay, so only the code byte round-trips for those kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoredAction {
    KeyDown(u8),
    KeyUp(u8),
    MouseDown(StoredMouseButton),
    MouseUp(StoredMouseButton),
    DelayMs(u32),
    RawEvent {
        raw_code: u8,
        delay_ms: u32,
        down: bool,
    },
}

/// A macro as persisted by the store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedMacro {
    pub id: MacroId,
    pub name: String,
    pub repeat: StoredRepeat,
    pub actions: Vec<StoredAction>,
}

fn key_down(usage: u8) -> Action {
    if (0xe0..=0xe7).contains(&usage) {
        Action::ModifierDown { usage }
    } else {
        Action::KeyDown { usage }
    }
}

fn key_up(usage: u8) -> Action {
    if (0xe0..=0xe7).contains(&usage) {
        Action::ModifierUp { usage }
    } else {
        Action::KeyUp { usage }
    }
}

impl SavedMacro {
    /// Converts to an `aula-proto` macro, enforcing the protocol
    /// limits (name length, loop count, delay placement, key
    /// usages) exactly as `aula_proto::Macro::new` does.
    pub fn to_proto(&self) -> Result<aula_proto::Macro, aula_proto::MacroError> {
        let mut actions = Vec::with_capacity(self.actions.len());
        for action in &self.actions {
            match *action {
                StoredAction::KeyDown(usage) => actions.push(key_down(usage)),
                StoredAction::KeyUp(usage) => actions.push(key_up(usage)),
                StoredAction::MouseDown(button) => actions.push(Action::MouseButtonDown {
                    button: button.to_proto(),
                }),
                StoredAction::MouseUp(button) => actions.push(Action::MouseButtonUp {
                    button: button.to_proto(),
                }),
                StoredAction::DelayMs(ms) => actions.push(Action::Delay(ms)),
                StoredAction::RawEvent {
                    raw_code,
                    delay_ms,
                    down,
                } => {
                    if delay_ms > 0 {
                        actions.push(Action::Delay(delay_ms));
                    }
                    actions.push(if down {
                        key_down(raw_code)
                    } else {
                        key_up(raw_code)
                    });
                }
            }
        }
        aula_proto::Macro::new(self.name.clone(), self.repeat.into(), actions)
    }

    /// Converts an `aula-proto` macro into the stored form under
    /// `id`. A delay before an unnamed action folds into that
    /// action's [`StoredAction::RawEvent`]; delays before named
    /// actions stay standalone [`StoredAction::DelayMs`] entries.
    pub fn from_proto(id: MacroId, mac: &aula_proto::Macro) -> Self {
        let mut actions = Vec::with_capacity(mac.actions.len());
        let mut pending_delay: Option<u32> = None;
        for action in &mac.actions {
            match *action {
                Action::Delay(ms) => {
                    push_pending_delay(&mut actions, &mut pending_delay);
                    pending_delay = Some(ms);
                }
                Action::KeyDown { usage } | Action::ModifierDown { usage } => {
                    push_pending_delay(&mut actions, &mut pending_delay);
                    actions.push(StoredAction::KeyDown(usage));
                }
                Action::KeyUp { usage } | Action::ModifierUp { usage } => {
                    push_pending_delay(&mut actions, &mut pending_delay);
                    actions.push(StoredAction::KeyUp(usage));
                }
                Action::MouseButtonDown { button } => {
                    push_pending_delay(&mut actions, &mut pending_delay);
                    actions.push(StoredAction::MouseDown(button.into()));
                }
                Action::MouseButtonUp { button } => {
                    push_pending_delay(&mut actions, &mut pending_delay);
                    actions.push(StoredAction::MouseUp(button.into()));
                }
                Action::MouseMoveX { delta } | Action::MouseMoveY { delta } => {
                    let delay_ms = pending_delay.take().unwrap_or(0);
                    actions.push(StoredAction::RawEvent {
                        raw_code: delta as u8,
                        delay_ms,
                        down: true,
                    });
                }
                Action::MouseWheel { delta } => {
                    let delay_ms = pending_delay.take().unwrap_or(0);
                    actions.push(StoredAction::RawEvent {
                        raw_code: delta as u8,
                        delay_ms,
                        down: true,
                    });
                }
                Action::Unknown(bytes) => {
                    let delay_ms = pending_delay
                        .take()
                        .unwrap_or_else(|| unknown_delay_ms(bytes));
                    actions.push(StoredAction::RawEvent {
                        raw_code: bytes[3],
                        delay_ms,
                        down: (bytes[0] & 0x80) == 0,
                    });
                }
            }
        }
        push_pending_delay(&mut actions, &mut pending_delay);
        SavedMacro {
            id,
            name: mac.name.clone(),
            repeat: mac.repeat.into(),
            actions,
        }
    }
}

fn push_pending_delay(actions: &mut Vec<StoredAction>, pending: &mut Option<u32>) {
    if let Some(ms) = pending.take() {
        actions.push(StoredAction::DelayMs(ms));
    }
}

/// The 20-bit delay packed into an undecoded wire event.
fn unknown_delay_ms(bytes: [u8; 4]) -> u32 {
    ((u32::from(bytes[0]) & 0x0f) << 16) | (u32::from(bytes[1]) << 8) | u32::from(bytes[2])
}

#[cfg(test)]
#[path = "macros_tests.rs"]
mod tests;
