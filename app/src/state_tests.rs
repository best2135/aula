use super::*;

#[test]
fn starts_on_lighting_with_no_device() {
    let s = Studio::default();
    assert_eq!(s.section, Section::Lighting);
    assert_eq!(s.connection, Connection::NotConnected);
    assert_eq!(s.connection.label(), "Device: not connected");
    assert_eq!(s.effect, Effect::RainbowWave);
}

#[test]
fn disabled_sections_cannot_be_selected() {
    let mut s = Studio::default();
    for section in [Section::Keys, Section::Macros, Section::Device] {
        assert!(!s.step(Event::SelectSection(section)));
        assert_eq!(s.section, Section::Lighting);
    }
    // Re-selecting the live section is a no-op too.
    assert!(!s.step(Event::SelectSection(Section::Lighting)));
}

#[test]
fn tick_advances_the_wave_clock_once() {
    let mut s = Studio::default();
    assert!(s.step(Event::Tick(0.5)));
    assert_eq!(s.phase, 0.5);
    assert!(!s.step(Event::Tick(0.5)), "same instant: nothing changed");
}

#[test]
fn picking_a_color_syncs_the_hex_field() {
    let mut s = Studio::default();
    let hsv = Hsv::from_hex("#ff8800").unwrap_or_else(|| Hsv::new(30.0, 1.0, 1.0));
    assert!(s.step(Event::PickColor(hsv)));
    assert_eq!(s.accent.hex(), "#ff8800");
    assert_eq!(s.accent_hex.text, "#ff8800");
}

#[test]
fn effect_switching_is_a_noop_when_already_there() {
    let mut s = Studio::default();
    assert!(!s.step(Event::SetEffect(Effect::RainbowWave)));
    assert!(s.step(Event::SetEffect(Effect::SolidColor)));
    assert_eq!(s.effect, Effect::SolidColor);
}

#[test]
fn pressing_a_key_selects_it() {
    let mut s = Studio::default();
    assert!(s.step(Event::PressKey(2, 3)));
    assert_eq!(s.selected_key, Some((2, 3)));
}

#[test]
fn connected_label_names_the_model() {
    let c = Connection::Connected {
        model: "AULA F75".to_owned(),
    };
    assert_eq!(c.label(), "Device: AULA F75");
}
