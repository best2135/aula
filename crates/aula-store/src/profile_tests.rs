#![allow(clippy::unwrap_used)]

use super::*;

#[test]
fn blank_profile_has_valid_zeroed_blocks() {
    let profile = Profile::blank(ProfileId(7), "Blank");
    assert_eq!(profile.id, ProfileId(7));
    assert_eq!(profile.name, "Blank");
    assert_eq!(profile.lighting_mode, LightingMode::Onboard);

    let led = profile.led_block().unwrap();
    assert_eq!(led.footer, aula_proto::LED_FOOTER);
    assert_eq!(led.mode, aula_proto::Effect::Off);
    assert_eq!(led.encode().len(), aula_proto::LED_BLOCK_LEN);

    let normal = profile.normal_layer().unwrap();
    assert!(
        normal
            .entries
            .iter()
            .all(|e| *e == aula_proto::KeyAction::Disabled)
    );

    let colors = profile.colors().unwrap();
    assert!(
        colors
            .colors
            .iter()
            .all(|c| *c == aula_proto::Rgb::default())
    );

    let palette = profile.palette().unwrap();
    assert_eq!(palette.encode().len(), aula_proto::RGB_TABLE_LEN);
}

#[test]
fn typed_setters_round_trip_through_hex() {
    let mut profile = Profile::blank(ProfileId(1), "Round trip");

    let mut layer = aula_proto::Keymap {
        entries: [aula_proto::KeyAction::Disabled; aula_proto::MATRIX_ENTRIES],
    };
    layer.entries[0] = aula_proto::KeyAction::keyboard(0x04);
    layer.entries[5] = aula_proto::KeyAction::Fn;
    profile.set_normal_layer(&layer);
    assert_eq!(profile.normal_layer().unwrap(), layer);

    let mut fn_layer = aula_proto::Keymap {
        entries: [aula_proto::KeyAction::Disabled; aula_proto::MATRIX_ENTRIES],
    };
    fn_layer.entries[2] = aula_proto::KeyAction::Media(0x0cd);
    profile.set_fn_layer(&fn_layer);
    assert_eq!(profile.fn_layer().unwrap(), fn_layer);

    let mut colors = aula_proto::ColorTable {
        colors: [aula_proto::Rgb::default(); aula_proto::MATRIX_ENTRIES],
    };
    colors.colors[3] = aula_proto::Rgb::new(0xaa, 0xbb, 0xcc);
    profile.set_colors(&colors);
    assert_eq!(profile.colors().unwrap(), colors);

    let mut palette = aula_proto::RgbTable {
        palettes: [[aula_proto::Rgb::default(); aula_proto::RGB_COLORS_PER_PALETTE];
            aula_proto::RGB_PALETTES],
        trailer: [0; aula_proto::RGB_TABLE_TRAILER],
    };
    palette.palettes[1][0] = aula_proto::Rgb::new(1, 2, 3);
    profile.set_palette(&palette);
    assert_eq!(profile.palette().unwrap(), palette);

    let mut led = profile.led_block().unwrap();
    led.set_mode(aula_proto::Effect::Static);
    profile.set_led_block(&led);
    assert_eq!(profile.led_block().unwrap(), led);
}

#[test]
fn hex_blobs_are_compact_lowercase() {
    let profile = Profile::blank(ProfileId(1), "Hex");
    assert_eq!(profile.led_block_hex.len(), aula_proto::LED_BLOCK_LEN * 2);
    assert!(profile.led_block_hex.ends_with("5aa5"));
    assert_eq!(profile.normal_layer_hex.len(), aula_proto::MATRIX_LEN * 2);
    assert_eq!(profile.colors_hex.len(), aula_proto::COLOR_TABLE_LEN * 2);
    assert_eq!(profile.palette_hex.len(), aula_proto::RGB_TABLE_LEN * 2);
    for text in [
        &profile.led_block_hex,
        &profile.normal_layer_hex,
        &profile.fn_layer_hex,
        &profile.colors_hex,
        &profile.palette_hex,
    ] {
        assert!(
            text.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
    }
}

#[test]
fn corrupt_hex_is_an_error_not_a_panic() {
    let mut profile = Profile::blank(ProfileId(1), "Bad");
    profile.led_block_hex = "zz".to_string();
    assert!(profile.led_block().is_err());

    profile.led_block_hex = "00".repeat(aula_proto::LED_BLOCK_LEN);
    // Right length, wrong footer.
    assert!(matches!(
        profile.led_block(),
        Err(aula_proto::LedError::Footer([0, 0]))
    ));

    profile.normal_layer_hex = "00".to_string();
    assert!(matches!(
        profile.normal_layer(),
        Err(aula_proto::KeymapError::Length(1))
    ));

    profile.colors_hex = "0".to_string();
    assert!(profile.colors().is_err());
    assert!(profile.validate_blobs().is_err());
}

#[test]
fn stored_repeat_converts_losslessly() {
    for repeat in [
        aula_proto::Repeat::Times(1),
        aula_proto::Repeat::Times(9),
        aula_proto::Repeat::UntilReleased,
        aula_proto::Repeat::UntilAnyKeyPressed,
        aula_proto::Repeat::Unset,
        aula_proto::Repeat::Other(3),
        aula_proto::Repeat::Other(200),
    ] {
        let stored = StoredRepeat::from(repeat);
        assert_eq!(aula_proto::Repeat::from(stored), repeat);
        assert_eq!(StoredRepeat::from_proto(repeat), stored);
        assert_eq!(stored.to_proto(), repeat);
    }
    assert_eq!(StoredRepeat::default(), StoredRepeat::Times(1));
    assert_eq!(
        StoredRepeat::Other(3).to_proto().hardware_mode_count(),
        (3, 1)
    );
}

#[test]
fn stored_layer_converts() {
    assert_eq!(
        aula_proto::Layer::from(StoredLayer::Normal),
        aula_proto::Layer::Normal
    );
    assert_eq!(
        aula_proto::Layer::from(StoredLayer::Fn),
        aula_proto::Layer::Fn
    );
    assert_eq!(StoredLayer::from(aula_proto::Layer::Fn), StoredLayer::Fn);
    assert_eq!(StoredLayer::default(), StoredLayer::Normal);
}

#[test]
fn ids_display_and_order() {
    assert_eq!(ProfileId(42).to_string(), "42");
    assert_eq!(MacroId(3).to_string(), "3");
    assert!(ProfileId(1) < ProfileId(2));
    assert!(MacroId(2) > MacroId(1));
}

#[test]
fn lighting_mode_and_profile_serde_round_trip() {
    let mut profile = Profile::blank(ProfileId(4), "Modes");
    let mut params = std::collections::BTreeMap::new();
    params.insert("speed".to_string(), StoredParamValue::Float(0.5));
    params.insert("count".to_string(), StoredParamValue::Int(-3));
    params.insert("on".to_string(), StoredParamValue::Bool(true));
    params.insert(
        "tint".to_string(),
        StoredParamValue::Color([0x10, 0x20, 0x30]),
    );
    profile.lighting_mode = LightingMode::Software {
        effect_id: "ripples".to_string(),
        params,
        brightness: 0.75,
        gamma: 1.4,
    };
    profile.macro_bindings.push(KeyMacroBinding {
        layer: StoredLayer::Fn,
        led_index: 9,
        macro_id: MacroId(11),
        repeat: StoredRepeat::UntilReleased,
    });

    let json = serde_json::to_string(&profile).unwrap();
    assert!(json.contains("\"led_block_hex\":\""));
    let back: Profile = serde_json::from_str(&json).unwrap();
    assert_eq!(back, profile);
}
