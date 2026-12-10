//! The studio's palette: near-black, white hairlines, one signal orange
//! for live, record and selection. Every other color comes from the
//! keyboard's LEDs.

use aula_proto::Rgb;
use rune::{Color, TextStyle};

fn hex(s: &str) -> Color {
    rune::color::hex(s).unwrap_or(Color::WHITE)
}

pub fn bg() -> Color {
    hex("#070708")
}
pub fn panel() -> Color {
    hex("#0B0B0D")
}
pub fn field() -> Color {
    hex("#0E0E11")
}
pub fn raised() -> Color {
    hex("#141418")
}
pub fn text() -> Color {
    hex("#F2F2F2")
}
pub fn soft() -> Color {
    hex("#C8C8CE")
}
pub fn muted() -> Color {
    hex("#9A9AA4")
}
pub fn dim() -> Color {
    hex("#6A6A74")
}
pub fn ink() -> Color {
    hex("#0A0A0B")
}
pub fn accent() -> Color {
    hex("#FF5B2E")
}
pub fn accent_soft() -> Color {
    hex("#FF9A7A")
}
pub fn warn() -> Color {
    hex("#FFB020")
}

pub fn line() -> Color {
    Color::WHITE.alpha(0.06)
}

pub fn edge() -> Color {
    Color::WHITE.alpha(0.12)
}

pub fn hover() -> Color {
    Color::WHITE.alpha(0.06)
}

pub const TABULAR: &str = "tnum";

pub const WORDMARK: TextStyle = TextStyle::new(15.0, 600.0);
pub const TAB: TextStyle = TextStyle::new(14.5, 500.0);
pub const HEADING: TextStyle = TextStyle::new(16.0, 600.0);
pub const TITLE: TextStyle = TextStyle::new(20.0, 600.0);
pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
pub const LABEL: TextStyle = TextStyle::new(13.0, 500.0);
pub const SMALL: TextStyle = TextStyle::new(12.5, 500.0).features(TABULAR);
pub const OVERLINE: TextStyle = TextStyle::new(11.5, 600.0).tracking(0.7);

fn decode(c: u8) -> f32 {
    let v = f32::from(c) / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// An sRGB byte color from the protocol as a Rune color.
pub fn led(c: Rgb) -> Color {
    Color {
        r: decode(c.r),
        g: decode(c.g),
        b: decode(c.b),
        a: 1.0,
    }
}

/// Rune's kit controls (sliders, switches, the color picker) in this
/// palette: white fills, orange focus.
pub fn kit() -> rune_kit::Kit {
    let mut k = rune_kit::Kit::neutral(true);
    k.c.bg_accent = text();
    k.c.text_accent = text();
    k.c.icon_accent = text();
    k.c.border_focus = accent();
    k
}
