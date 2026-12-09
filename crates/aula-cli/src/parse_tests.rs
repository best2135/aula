#![allow(clippy::unwrap_used)]

use super::*;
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
fn raw_refuses_wrong_length_and_report_id() {
    assert!(validate_raw(&[0x13, 0x05]).is_err());
    let mut bytes = *model_query().bytes();
    bytes[0] = 0x06;
    assert!(validate_raw(&bytes).is_err());
}
