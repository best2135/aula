use aula_fx::{ParamValue, SPECS};

use super::*;

fn index_of(id: &str) -> usize {
    SPECS.iter().position(|s| s.id == id).unwrap()
}

#[test]
fn opens_on_lighting_with_a_preview() {
    let s = Studio::default();
    assert_eq!(s.tab, Tab::Lighting);
    assert_eq!(s.link, Link::Preview);
    assert_eq!(s.colors.len(), F75_ANSI.keys.len());
}

#[test]
fn every_tab_opens() {
    let mut s = Studio::default();
    for tab in Tab::ALL {
        s.step(Event::SelectTab(tab));
        assert_eq!(s.tab, tab);
    }
}

#[test]
fn choosing_an_effect_tells_the_engine_once() {
    let mut s = Studio::default();
    let i = index_of("starlight");
    let cmds = s.step(Event::SelectEffect(i));
    assert!(matches!(cmds.as_slice(), [Cmd::Effect(e)] if e.id() == "starlight"));
    assert!(s.step(Event::SelectEffect(i)).is_empty());
}

#[test]
fn picking_a_color_sets_the_bound_parameter() {
    let mut s = Studio::default();
    s.step(Event::SelectEffect(index_of("static")));
    let name = s.color_param.expect("static has a color");
    let cmds = s.step(Event::PickColor(rgb_to_hsv(Rgb::new(255, 0, 0))));
    assert_eq!(
        cmds,
        vec![Cmd::Param(name, ParamValue::Color(Rgb::new(255, 0, 0)))]
    );
}

#[test]
fn the_local_preview_renders_static_color_on_every_key() {
    let mut s = Studio::default();
    s.step(Event::SelectEffect(index_of("static")));
    s.step(Event::PickColor(rgb_to_hsv(Rgb::new(0, 0, 255))));
    s.step(Event::Tick(0.5));
    assert!(s.colors.iter().all(|c| c.b > 200 && c.r < 30));
}

#[test]
fn engine_frames_replace_the_preview_only_when_whole() {
    let mut s = Studio::default();
    s.step(Event::EngineLink(Link::Live));
    let n = s.colors.len();
    s.step(Event::EngineFrame(vec![Rgb::new(9, 9, 9); n]));
    assert!(s.colors.iter().all(|c| *c == Rgb::new(9, 9, 9)));
    s.step(Event::EngineFrame(vec![Rgb::new(1, 1, 1); 3]));
    assert!(s.colors.iter().all(|c| *c == Rgb::new(9, 9, 9)));
}

#[test]
fn brightness_is_clamped_and_forwarded() {
    let mut s = Studio::default();
    assert_eq!(s.step(Event::SetBrightness(2.0)), Vec::<Cmd>::new());
    assert_eq!(
        s.step(Event::SetBrightness(0.4)),
        vec![Cmd::Brightness(0.4)]
    );
}

#[test]
fn a_macro_binds_to_the_clicked_key_and_unbinds_when_deleted() {
    use crate::macros::MacrosEvent;
    use aula_proto::{KeyAction, KeyId, Layer};
    let at = |id| F75_ANSI.keys.iter().position(|k| k.id == id).unwrap();
    let mut s = Studio::default();
    s.step(Event::SelectTab(Tab::Macros));
    s.step(Event::Macros(MacrosEvent::New));
    s.step(Event::Macros(MacrosEvent::New));
    s.step(Event::Macros(MacrosEvent::ChooseKey(true)));
    s.step(Event::SelectKey(at(KeyId::F5)));
    assert_eq!(s.keys.macro_keys(1), vec![(Layer::Normal, at(KeyId::F5))]);
    assert_eq!(s.selected_key, None);

    // Choosing again moves the binding instead of adding a second key.
    s.step(Event::Macros(MacrosEvent::ChooseKey(true)));
    s.step(Event::SelectKey(at(KeyId::F6)));
    assert_eq!(s.keys.macro_keys(1), vec![(Layer::Normal, at(KeyId::F6))]);

    // Deleting macro 1 of 2 shifts macro 2's binding down to index 0.
    s.step(Event::Macros(MacrosEvent::Select(0)));
    s.step(Event::Macros(MacrosEvent::Delete));
    assert_eq!(s.keys.macro_keys(0), vec![(Layer::Normal, at(KeyId::F6))]);
    s.step(Event::Macros(MacrosEvent::Delete));
    let f6 = F75_ANSI.keys[at(KeyId::F6)].led;
    assert_eq!(s.keys.action(Layer::Normal, f6), KeyAction::keyboard(0x3f));
}
