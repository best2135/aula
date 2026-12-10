#![allow(clippy::unwrap_used)]

use super::*;
use aula_proto::KeyAction;
use aula_proto::model_query;

#[test]
fn rgb_parses_six_hex_digits() {
    assert_eq!(parse_rgb("ff0000").unwrap(), Rgb::new(0xff, 0x00, 0x00));
    assert_eq!(parse_rgb("#00FF00").unwrap(), Rgb::new(0x00, 0xff, 0x00));
    assert!(parse_rgb("ff00").is_err());
    assert!(parse_rgb("gggggg").is_err());
    assert!(parse_rgb("").is_err());
}

#[test]
fn key_names_parse_case_insensitively_to_led_indexes() {
    for (name, id, led) in [
        ("space", KeyId::Space, 35),
        ("SPACE", KeyId::Space, 35),
        ("esc", KeyId::Esc, 0),
        ("f1", KeyId::F1, 12),
        ("a", KeyId::A, 9),
        ("u", KeyId::U, 44),
        ("lshift", KeyId::LeftShift, 4),
        ("fn", KeyId::Fn, 53),
        ("up", KeyId::UpArrow, 82),
    ] {
        assert_eq!(parse_key_name(name).unwrap(), id, "name {name}");
        assert_eq!(F75_ANSI.key(id).unwrap().led, led, "name {name}");
    }
    let err = parse_key_name("nope").unwrap_err();
    assert!(err.contains("unknown key name"), "err: {err}");
    assert!(err.contains("space"), "err lists valid names: {err}");
}

#[test]
fn key_name_round_trips_for_every_f75_key() {
    for key in F75_ANSI.keys {
        assert_eq!(parse_key_name(key_name(key.id)).unwrap(), key.id);
    }
    assert_eq!(valid_key_names().split(", ").count(), 80);
}

#[test]
fn hex_bytes_join_tokens() {
    let parts = ["13", "05", "01"]
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    assert_eq!(parse_hex_bytes(&parts).unwrap(), vec![0x13, 0x05, 0x01]);
    assert_eq!(
        parse_hex_bytes(&["130501".to_string()]).unwrap(),
        vec![0x13, 0x05, 0x01]
    );
    assert!(parse_hex_bytes(&["123".to_string()]).is_err());
    assert!(parse_hex_bytes(&["zz".to_string()]).is_err());
    assert!(parse_hex_bytes(&[]).is_err());
}

#[test]
fn layer_names_parse() {
    assert_eq!(parse_layer("normal").unwrap(), Layer::Normal);
    assert_eq!(parse_layer("fn").unwrap(), Layer::Fn);
    assert_eq!(parse_layer("FN").unwrap(), Layer::Fn);
    let err = parse_layer("tap").unwrap_err();
    assert!(err.contains("normal, fn"), "err: {err}");
    assert_eq!(Layer::Fn.sub(), 1);
}

#[test]
fn format_keymap_lists_named_keys_and_special_indexes() {
    let mut keymap = Keymap::parse(&vec![0u8; aula_proto::MATRIX_LEN]).unwrap();
    assert!(keymap.set(0, KeyAction::keyboard(0x29)));
    assert!(keymap.set(35, KeyAction::keyboard(0x2c)));
    assert!(keymap.set(53, KeyAction::Fn));
    assert!(keymap.set(84, KeyAction::system(0x1d)));
    let lines = format_keymap(&keymap);
    assert_eq!(lines.len(), aula_proto::MATRIX_ENTRIES);
    assert_eq!(lines[0], "  0 esc          Esc");
    assert_eq!(lines[35], " 35 space        Space");
    assert_eq!(lines[53], " 53 fn           Fn");
    assert_eq!(lines[84], " 84 knob         System function 0x1d");
    assert_eq!(lines[75], " 75 index-75     Disabled");
    assert_eq!(lines[90], " 90 index-90     Disabled");
    assert_eq!(key_name_for_led(84), "knob");
}

#[test]
fn color_group_validation_accepts_only_0_to_15() {
    assert_eq!(validate_color_group(0).unwrap(), 0);
    assert_eq!(validate_color_group(15).unwrap(), 15);
    let err = validate_color_group(16).unwrap_err();
    assert!(err.contains("0..=15"), "err: {err}");
    assert!(validate_color_group(255).is_err());
}

#[test]
fn format_colors_skips_black_unless_all() {
    let mut table = ColorTable {
        colors: [Rgb::default(); aula_proto::MATRIX_ENTRIES],
    };
    table.colors[0] = Rgb::new(0xff, 0x00, 0x00);
    table.colors[35] = Rgb::new(0x00, 0xff, 0x80);
    table.colors[84] = Rgb::new(0xaa, 0xbb, 0xcc);

    let lines = format_colors(&table, false);
    assert_eq!(
        lines,
        vec![
            "0 esc #ff0000".to_string(),
            "35 space #00ff80".to_string(),
            "84 knob #aabbcc".to_string(),
        ]
    );

    let all = format_colors(&table, true);
    assert_eq!(all.len(), aula_proto::MATRIX_ENTRIES);
    assert_eq!(all[1], "1 grave #000000");
    assert_eq!(all[12], "12 f1 #000000");
    assert_eq!(all[75], "75 index-75 #000000");

    let black = ColorTable {
        colors: [Rgb::default(); aula_proto::MATRIX_ENTRIES],
    };
    assert!(format_colors(&black, false).is_empty());
    assert_eq!(
        format_colors(&black, true).len(),
        aula_proto::MATRIX_ENTRIES
    );
    assert_eq!(hex_color(Rgb::new(0x0a, 0xb0, 0x0c)), "#0ab00c");
}

#[test]
fn format_palette_lists_every_palette_as_hex_row() {
    let mut table = RgbTable {
        palettes: [[Rgb::default(); aula_proto::RGB_COLORS_PER_PALETTE]; aula_proto::RGB_PALETTES],
        trailer: [0; aula_proto::RGB_TABLE_TRAILER],
    };
    table.palettes[0][0] = Rgb::new(0xff, 0x00, 0x00);
    table.palettes[0][1] = Rgb::new(0x00, 0xff, 0x00);
    table.palettes[22][6] = Rgb::new(0x12, 0x34, 0x56);

    let lines = format_palette(&table);
    assert_eq!(lines.len(), aula_proto::RGB_PALETTES);
    assert_eq!(
        lines[0],
        "0: #ff0000 #00ff00 #000000 #000000 #000000 #000000 #000000"
    );
    assert!(lines[22].starts_with("22: "), "{}", lines[22]);
    assert!(lines[22].ends_with("#123456"), "{}", lines[22]);
}

#[test]
fn raw_accepts_the_documented_model_query() {
    assert_eq!(validate_raw(model_query().bytes()).unwrap(), model_query());
}

#[test]
fn raw_refuses_undocumented_command_bytes() {
    let mut bytes = *model_query().bytes();
    bytes[1] = 0x99;
    bytes[aula_proto::PACKET_LEN - 1] = bytes[..aula_proto::PACKET_LEN - 1]
        .iter()
        .fold(0u8, |s, &b| s.wrapping_add(b));
    let err = validate_raw(&bytes).unwrap_err();
    assert!(err.contains("undocumented"), "err: {err}");
}

#[test]
fn transport_names_parse_case_insensitively() {
    assert_eq!(parse_transport("auto").unwrap(), None);
    assert_eq!(parse_transport("AUTO").unwrap(), None);
    assert_eq!(parse_transport("Auto").unwrap(), None);
    assert_eq!(parse_transport("wired").unwrap(), Some(Transport::Wired));
    assert_eq!(parse_transport("WIRED").unwrap(), Some(Transport::Wired));
    assert_eq!(parse_transport("Wired").unwrap(), Some(Transport::Wired));
    assert_eq!(parse_transport("dongle").unwrap(), Some(Transport::Dongle));
    assert_eq!(parse_transport("DONGLE").unwrap(), Some(Transport::Dongle));
    assert_eq!(parse_transport("Dongle").unwrap(), Some(Transport::Dongle));
    let err = parse_transport("bluetooth").unwrap_err();
    assert!(err.contains("auto"), "err: {err}");
    assert!(err.contains("wired"), "err: {err}");
    assert!(err.contains("dongle"), "err: {err}");
    assert!(parse_transport("").is_err());
}

#[test]
fn solid_frame_sets_every_f75_key_led() {
    let color = Rgb::new(0x12, 0x34, 0x56);
    let frame = solid_frame(color);
    for key in F75_ANSI.keys {
        assert_eq!(frame.get(key.led), Some(color), "led {}", key.led);
    }
    assert_eq!(frame.len(), F75_ANSI.keys.len());
    assert_eq!(frame.get(84), None);
}

#[test]
fn keys_frame_sets_only_the_listed_leds() {
    let color = Rgb::new(0x00, 0xff, 0x00);
    let frame = keys_frame(color, &[35, 0]);
    assert_eq!(frame.get(35), Some(color));
    assert_eq!(frame.get(0), Some(color));
    assert_eq!(frame.len(), 2);
    assert_eq!(frame.get(1), None);
    assert_eq!(frame.get(53), None);
    assert!(keys_frame(color, &[]).is_empty());
}

#[test]
fn identify_frame_lights_one_led_and_dims_the_rest() {
    let active = Rgb::new(255, 255, 255);
    let rest = Rgb::new(0, 0, 64);
    let frame = identify_frame(35, active, rest);
    assert_eq!(frame.get(35), Some(active));
    for key in F75_ANSI.keys {
        if key.led != 35 {
            assert_eq!(frame.get(key.led), Some(rest), "led {}", key.led);
        }
    }
    assert_eq!(frame.len(), F75_ANSI.keys.len());
    let off_layout = identify_frame(84, active, rest);
    assert_eq!(off_layout.get(84), Some(active));
    assert_eq!(off_layout.get(35), Some(rest));
}

#[test]
fn raw_refuses_wrong_length_and_report_id() {
    assert!(validate_raw(&[0x13, 0x05]).is_err());
    let mut bytes = *model_query().bytes();
    bytes[0] = 0x06;
    assert!(validate_raw(&bytes).is_err());
}
