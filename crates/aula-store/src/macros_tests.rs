#![allow(clippy::unwrap_used)]

use super::*;

fn sample_proto() -> aula_proto::Macro {
    aula_proto::Macro::new(
        "sample",
        aula_proto::Repeat::Times(3),
        vec![
            aula_proto::Action::ModifierDown { usage: 0xe1 },
            aula_proto::Action::Delay(50),
            aula_proto::Action::KeyDown { usage: 0x04 },
            aula_proto::Action::KeyUp { usage: 0x04 },
            aula_proto::Action::ModifierUp { usage: 0xe1 },
            aula_proto::Action::MouseButtonDown {
                button: aula_proto::MouseButton::Left,
            },
            aula_proto::Action::MouseButtonUp {
                button: aula_proto::MouseButton::Left,
            },
        ],
    )
    .unwrap()
}

#[test]
fn proto_macro_round_trips_through_stored_form() {
    let proto = sample_proto();
    let saved = SavedMacro::from_proto(MacroId(9), &proto);
    assert_eq!(saved.id, MacroId(9));
    assert_eq!(saved.name, "sample");
    assert_eq!(saved.repeat, StoredRepeat::Times(3));
    assert_eq!(
        saved.actions,
        vec![
            StoredAction::KeyDown(0xe1),
            StoredAction::DelayMs(50),
            StoredAction::KeyDown(0x04),
            StoredAction::KeyUp(0x04),
            StoredAction::KeyUp(0xe1),
            StoredAction::MouseDown(StoredMouseButton::Left),
            StoredAction::MouseUp(StoredMouseButton::Left),
        ]
    );
    assert_eq!(saved.to_proto().unwrap(), proto);
}

#[test]
fn raw_event_expands_to_delay_and_key_press() {
    let saved = SavedMacro {
        id: MacroId(1),
        name: "raw".to_string(),
        repeat: StoredRepeat::Times(1),
        actions: vec![
            StoredAction::RawEvent {
                raw_code: 0x05,
                delay_ms: 25,
                down: true,
            },
            StoredAction::RawEvent {
                raw_code: 0x05,
                delay_ms: 0,
                down: false,
            },
            StoredAction::RawEvent {
                raw_code: 0xe0,
                delay_ms: 0,
                down: true,
            },
        ],
    };
    let proto = saved.to_proto().unwrap();
    assert_eq!(
        proto.actions,
        vec![
            aula_proto::Action::Delay(25),
            aula_proto::Action::KeyDown { usage: 0x05 },
            aula_proto::Action::KeyUp { usage: 0x05 },
            aula_proto::Action::ModifierDown { usage: 0xe0 },
        ]
    );
}

#[test]
fn unnamed_proto_actions_fold_their_delay_into_raw_events() {
    let proto = aula_proto::Macro::new(
        "moves",
        aula_proto::Repeat::default(),
        vec![
            aula_proto::Action::Delay(10),
            aula_proto::Action::MouseMoveY { delta: 3 },
            aula_proto::Action::MouseWheel { delta: -1 },
            aula_proto::Action::Unknown([0x80, 0x00, 0x64, 0x07]),
            aula_proto::Action::KeyDown { usage: 0x06 },
            aula_proto::Action::KeyUp { usage: 0x06 },
        ],
    )
    .unwrap();
    let saved = SavedMacro::from_proto(MacroId(2), &proto);
    assert_eq!(
        saved.actions,
        vec![
            StoredAction::RawEvent {
                raw_code: 3,
                delay_ms: 10,
                down: true,
            },
            StoredAction::RawEvent {
                raw_code: (-1i8) as u8,
                delay_ms: 0,
                down: true,
            },
            // Release bit set in the raw bytes; delay decoded from them.
            StoredAction::RawEvent {
                raw_code: 0x07,
                delay_ms: 100,
                down: false,
            },
            StoredAction::KeyDown(0x06),
            StoredAction::KeyUp(0x06),
        ]
    );
}

#[test]
fn to_proto_rejects_invalid_macros() {
    let zero_key = SavedMacro {
        id: MacroId(1),
        name: "bad".to_string(),
        repeat: StoredRepeat::Times(1),
        actions: vec![StoredAction::KeyDown(0)],
    };
    assert!(matches!(
        zero_key.to_proto(),
        Err(aula_proto::MacroError::ZeroKeyUsage)
    ));

    let trailing_delay = SavedMacro {
        id: MacroId(1),
        name: "bad".to_string(),
        repeat: StoredRepeat::Times(1),
        actions: vec![StoredAction::KeyDown(0x04), StoredAction::DelayMs(10)],
    };
    assert!(matches!(
        trailing_delay.to_proto(),
        Err(aula_proto::MacroError::TrailingDelay)
    ));

    let zero_repeat = SavedMacro {
        id: MacroId(1),
        name: "bad".to_string(),
        repeat: StoredRepeat::Times(0),
        actions: vec![StoredAction::KeyDown(0x04)],
    };
    assert!(matches!(
        zero_repeat.to_proto(),
        Err(aula_proto::MacroError::ZeroLoopCount)
    ));
}

#[test]
fn mouse_buttons_convert_both_ways() {
    for button in [
        aula_proto::MouseButton::Left,
        aula_proto::MouseButton::Right,
        aula_proto::MouseButton::Middle,
        aula_proto::MouseButton::Forward,
        aula_proto::MouseButton::Back,
    ] {
        let stored = StoredMouseButton::from(button);
        assert_eq!(aula_proto::MouseButton::from(stored), button);
        assert_eq!(StoredMouseButton::from_proto(button), stored);
        assert_eq!(stored.to_proto(), button);
    }
}

#[test]
fn saved_macro_serde_round_trip() {
    let saved = SavedMacro {
        id: MacroId(5),
        name: "serde".to_string(),
        repeat: StoredRepeat::Other(9),
        actions: vec![
            StoredAction::KeyDown(0x04),
            StoredAction::DelayMs(30),
            StoredAction::MouseUp(StoredMouseButton::Back),
            StoredAction::RawEvent {
                raw_code: 0x2a,
                delay_ms: 5,
                down: true,
            },
        ],
    };
    let json = serde_json::to_string(&saved).unwrap();
    let back: SavedMacro = serde_json::from_str(&json).unwrap();
    assert_eq!(back, saved);
}
