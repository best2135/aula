#![allow(clippy::unwrap_used)]

use super::*;

// Real F75 readback (research/f75-readback.md).
const LED_HEX: &str = concat!(
    "000303020000040407000f200100010000000100020100ff0200010001000301",
    "000000000000000000000000000000000000000000000000ffff093504370537",
    "0837093700370837093709370937083506370937093702370237043709370937",
    "0937074707470744074407440744074407440744040904040404040404045aa5"
);

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn transport_flag_parses_before_a_subcommand() {
    let cli = Cli::try_parse_from(["aula", "--transport", "wired", "info"]).unwrap();
    assert_eq!(cli.transport, "wired");
    assert_eq!(
        parse::parse_transport(&cli.transport).unwrap(),
        Some(Transport::Wired)
    );
    assert!(matches!(cli.command, Command::Info));
}

#[test]
fn transport_flag_parses_after_a_subcommand() {
    let cli = Cli::try_parse_from(["aula", "info", "--transport", "dongle"]).unwrap();
    assert_eq!(cli.transport, "dongle");
    assert_eq!(
        parse::parse_transport(&cli.transport).unwrap(),
        Some(Transport::Dongle)
    );
    assert!(matches!(cli.command, Command::Info));

    let cli = Cli::try_parse_from(["aula", "info", "--transport=wired"]).unwrap();
    assert_eq!(cli.transport, "wired");
    assert!(matches!(cli.command, Command::Info));
}

#[test]
fn transport_flag_defaults_to_auto_and_rejects_unknown_values() {
    let cli = Cli::try_parse_from(["aula", "info"]).unwrap();
    assert_eq!(cli.transport, "auto");
    assert_eq!(parse::parse_transport(&cli.transport).unwrap(), None);
    assert!(Cli::try_parse_from(["aula", "--transport", "bogus", "info"]).is_err());
    assert!(Cli::try_parse_from(["aula", "info", "--transport", "bogus"]).is_err());
}

#[test]
fn format_settings_prints_named_fields() {
    let mut block = LedBlock::parse(&unhex(LED_HEX)).unwrap();
    let text = format_settings(&block);
    assert!(text.contains("mode: Windmill (15)\n"), "{text}");
    assert!(text.contains("custom: false (raw 0)\n"), "{text}");
    assert!(text.contains("sleep: 60s (raw 2)\n"), "{text}");
    assert!(text.contains("debounce: stage 3 (raw 2)\n"), "{text}");
    assert!(text.contains("start_gp (0x0b): 32 (0x20)\n"), "{text}");
    assert!(text.contains("combo_value (0x16): 0\n"), "{text}");
    assert!(
        text.contains("  14 Windmill: brightness=2 speed=3 color=7\n"),
        "{text}"
    );
    assert!(
        text.contains("  0 Static: brightness=9 speed=3 color=5\n"),
        "{text}"
    );

    block.set_sleep(SleepTimer::Off);
    let text = format_settings(&block);
    assert!(text.contains("sleep: off (raw 0)\n"), "{text}");
}

#[test]
fn dump_bundle_json_carries_every_device_block() {
    let led_block = LedBlock::parse(&unhex(LED_HEX)).unwrap();
    let mut normal_layer = Keymap::parse(&vec![0u8; aula_proto::MATRIX_LEN]).unwrap();
    assert!(normal_layer.set(0, aula_proto::KeyAction::keyboard(0x29)));
    let mut fn_layer = Keymap::parse(&vec![0u8; aula_proto::MATRIX_LEN]).unwrap();
    assert!(fn_layer.set(53, aula_proto::KeyAction::Fn));
    let mut colors = ColorTable::all_off();
    colors.colors[0] = Rgb::new(0xff, 0x00, 0x00);
    let mut palette = RgbTable::parse(&vec![0u8; aula_proto::RGB_TABLE_LEN]).unwrap();
    palette.palettes[0][0] = Rgb::new(0x12, 0x34, 0x56);

    let json = build_dump_bundle_json(
        "Test dump",
        &led_block,
        &normal_layer,
        &fn_layer,
        &colors,
        &palette,
    )
    .unwrap();
    assert!(json.contains("\"schema_version\": 1"), "{json}");
    assert!(json.contains("\"macros\": []"), "{json}");

    let bundle: ProfileBundle = serde_json::from_str(&json).unwrap();
    assert_eq!(bundle.schema_version, SCHEMA_VERSION);
    assert!(bundle.macros.is_empty());
    assert_eq!(bundle.profile.id, ProfileId(1));
    assert_eq!(bundle.profile.name, "Test dump");
    assert_eq!(bundle.profile.led_block().unwrap(), led_block);
    assert_eq!(bundle.profile.normal_layer().unwrap(), normal_layer);
    assert_eq!(bundle.profile.fn_layer().unwrap(), fn_layer);
    assert_eq!(bundle.profile.colors().unwrap(), colors);
    assert_eq!(bundle.profile.palette().unwrap(), palette);
}

#[test]
fn dump_bundle_json_falls_back_to_a_default_name() {
    let profile = Profile::blank(ProfileId(1), "Seed");
    let led_block = profile.led_block().unwrap();
    let normal_layer = profile.normal_layer().unwrap();
    let fn_layer = profile.fn_layer().unwrap();
    let colors = profile.colors().unwrap();
    let palette = profile.palette().unwrap();

    for blank_name in ["", "   "] {
        let json = build_dump_bundle_json(
            blank_name,
            &led_block,
            &normal_layer,
            &fn_layer,
            &colors,
            &palette,
        )
        .unwrap();
        let bundle: ProfileBundle = serde_json::from_str(&json).unwrap();
        assert_eq!(bundle.profile.name, "Device dump");
    }
}
