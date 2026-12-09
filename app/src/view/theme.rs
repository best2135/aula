//! The studio's palette. A near-black room so the keyboard's light is
//! the brightest thing on screen, and one magenta accent from the app icon.

use aula_proto::Rgb;
use rune::{Color, TextStyle, oklch, oklcha};

pub fn bg() -> Color {
    oklch(0.13, 0.008, 270.0)
}

pub fn rail() -> Color {
    oklch(0.155, 0.009, 270.0)
}

pub fn panel() -> Color {
    oklch(0.165, 0.01, 270.0)
}

pub fn raised() -> Color {
    oklch(0.205, 0.012, 270.0)
}

pub fn hairline() -> Color {
    oklcha(1.0, 0.0, 0.0, 0.07)
}

pub fn text() -> Color {
    oklch(0.95, 0.005, 270.0)
}

pub fn muted() -> Color {
    oklch(0.66, 0.015, 270.0)
}

pub fn faint() -> Color {
    oklch(0.48, 0.015, 270.0)
}

pub fn accent() -> Color {
    oklch(0.66, 0.25, 328.0)
}

pub fn live() -> Color {
    oklch(0.78, 0.17, 152.0)
}

pub fn warn() -> Color {
    oklch(0.8, 0.15, 75.0)
}

pub const DISPLAY: TextStyle = TextStyle::new(22.0, 650.0);
pub const HEADING: TextStyle = TextStyle::new(15.0, 620.0);
pub const BODY: TextStyle = TextStyle::new(13.0, 420.0);
pub const SMALL: TextStyle = TextStyle::new(11.5, 520.0);
pub const OVERLINE: TextStyle = TextStyle::new(10.5, 650.0);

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

/// Mean of a set of key colors, for the light the board throws on the room.
pub fn mean(colors: &[Rgb]) -> Color {
    if colors.is_empty() {
        return Color::BLACK;
    }
    let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
    for c in colors {
        let l = led(*c);
        r += l.r;
        g += l.g;
        b += l.b;
    }
    let n = colors.len() as f32;
    Color {
        r: r / n,
        g: g / n,
        b: b / n,
        a: 1.0,
    }
}
