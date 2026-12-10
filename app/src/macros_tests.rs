use super::*;

const T: KeyAction = KeyAction::keyboard(0x17);
const CTRL_C: KeyAction = KeyAction::keyboard_with_modifiers(0x01, 0x06);

fn recording(steps: &[(KeyAction, u64)]) -> Macros {
    let mut m = Macros::default();
    m.step(MacrosEvent::New);
    m.step(MacrosEvent::Record(true));
    for &(tap, at_ms) in steps {
        m.step(MacrosEvent::Pressed { tap, at_ms });
    }
    m
}

fn steps(m: &Macros) -> Vec<Step> {
    m.current().unwrap().steps.clone()
}

#[test]
fn a_new_macro_is_selected_and_named() {
    let mut m = Macros::default();
    m.step(MacrosEvent::New);
    m.step(MacrosEvent::New);
    assert_eq!(m.selected, Some(1));
    assert_eq!(m.current().unwrap().name, "Macro 2");
    assert_eq!(m.name.text, "Macro 2");
}

#[test]
fn recording_keeps_the_gaps_between_presses() {
    let m = recording(&[(CTRL_C, 1000), (T, 1250), (T, 1253)]);
    assert_eq!(
        steps(&m),
        vec![
            Step::Tap(CTRL_C),
            Step::Wait(250),
            Step::Tap(T),
            Step::Tap(T)
        ]
    );
}

#[test]
fn presses_outside_recording_are_ignored() {
    let mut m = Macros::default();
    m.step(MacrosEvent::New);
    m.step(MacrosEvent::Pressed { tap: T, at_ms: 0 });
    assert!(steps(&m).is_empty());
}

#[test]
fn removing_a_tap_merges_the_waits_around_it() {
    let mut m = recording(&[(T, 0), (CTRL_C, 100), (T, 300)]);
    m.step(MacrosEvent::RemoveStep(2));
    assert_eq!(steps(&m), vec![Step::Tap(T), Step::Wait(300), Step::Tap(T)]);
    m.step(MacrosEvent::RemoveStep(2));
    assert_eq!(steps(&m), vec![Step::Tap(T)]);
}

#[test]
fn waits_nudge_in_steps_and_stay_positive() {
    let mut m = recording(&[(T, 0), (T, 15)]);
    m.step(MacrosEvent::Nudge(1, false));
    m.step(MacrosEvent::Nudge(1, false));
    assert_eq!(steps(&m)[1], Step::Wait(1));
    m.step(MacrosEvent::Nudge(1, true));
    assert_eq!(steps(&m)[1], Step::Wait(11));
}

#[test]
fn a_recipe_becomes_a_valid_device_macro() {
    let m = recording(&[(CTRL_C, 0), (T, 40)]);
    let mac = m.current().unwrap().to_macro().unwrap();
    assert_eq!(
        mac.actions,
        vec![
            Action::ModifierDown { usage: 0xe0 },
            Action::KeyDown { usage: 0x06 },
            Action::KeyUp { usage: 0x06 },
            Action::ModifierUp { usage: 0xe0 },
            Action::Delay(40),
            Action::KeyDown { usage: 0x17 },
            Action::KeyUp { usage: 0x17 },
        ]
    );
}

#[test]
fn deleting_tells_the_keymap_which_macro_went() {
    let mut m = Macros::default();
    m.step(MacrosEvent::New);
    m.step(MacrosEvent::New);
    m.step(MacrosEvent::Select(0));
    assert_eq!(m.step(MacrosEvent::Delete), KeymapFix::Removed(0));
    assert_eq!(m.list.len(), 1);
    assert_eq!(m.current().unwrap().name, "Macro 2");
}
