use aula_proto::Rgb;

/// Linear-light RGB, the working space for all effect math.
///
/// Blending and scaling in linear light avoids the muddy midpoints and
/// darkened overlaps you get when interpolating gamma-encoded values.
/// Colors chosen in the UI arrive as sRGB bytes and are decoded with a
/// plain 2.2 power curve; the final encode applies the inverse curve
/// (scaled by the engine gamma), so a 2.2 gamma round-trips exactly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearRgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

pub(crate) fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

pub(crate) fn clamp01(v: f32) -> f32 {
    let v = finite_or(v, 0.0);
    v.clamp(0.0, 1.0)
}

impl LinearRgb {
    pub const BLACK: LinearRgb = LinearRgb {
        r: 0.0,
        g: 0.0,
        b: 0.0,
    };

    pub const fn new(r: f32, g: f32, b: f32) -> LinearRgb {
        LinearRgb { r, g, b }
    }

    /// Decode an sRGB color to linear light (gamma 2.2 decode).
    pub fn from_srgb(c: Rgb) -> LinearRgb {
        LinearRgb {
            r: decode(c.r),
            g: decode(c.g),
            b: decode(c.b),
        }
    }

    /// Encode to bytes, applying master brightness and gamma last.
    /// Non-finite channels become 0 so no layout or time value can
    /// ever produce a NaN-driven byte.
    pub fn to_srgb(self, brightness: f32, gamma: f32) -> Rgb {
        let b = clamp01(finite_or(brightness, 0.0));
        let inv = 1.0
            / if gamma.is_finite() && gamma > 0.05 {
                gamma
            } else {
                2.2
            };
        Rgb::new(
            encode(self.r, b, inv),
            encode(self.g, b, inv),
            encode(self.b, b, inv),
        )
    }

    pub fn scale(self, k: f32) -> LinearRgb {
        let k = finite_or(k, 0.0);
        LinearRgb {
            r: self.r * k,
            g: self.g * k,
            b: self.b * k,
        }
    }

    /// Additive blend, clamped later at encode time.
    pub fn plus(self, other: LinearRgb) -> LinearRgb {
        LinearRgb {
            r: self.r + other.r,
            g: self.g + other.g,
            b: self.b + other.b,
        }
    }

    pub fn lerp(self, other: LinearRgb, t: f32) -> LinearRgb {
        let t = clamp01(t);
        LinearRgb {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
        }
    }

    /// HSV with hue as turns (0..1 wraps) and s/v clamped to 0..1.
    /// Computed in the sRGB cube, then decoded to linear light so
    /// gradients between hues stay smooth in linear space.
    pub fn from_hsv(hue: f32, sat: f32, val: f32) -> LinearRgb {
        let h = finite_or(hue, 0.0).fract();
        let h = if h < 0.0 { h + 1.0 } else { h };
        let s = clamp01(sat);
        let v = clamp01(val);
        let h6 = h * 6.0;
        let f = h6 - h6.floor();
        let p = v * (1.0 - s);
        let q = v * (1.0 - f * s);
        let t = v * (1.0 - (1.0 - f) * s);
        let (r, g, b) = match (h6.floor() as i32).rem_euclid(6) {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        LinearRgb {
            r: r.powf(2.2),
            g: g.powf(2.2),
            b: b.powf(2.2),
        }
    }
}

fn decode(byte: u8) -> f32 {
    (f32::from(byte) / 255.0).powf(2.2)
}

fn encode(channel: f32, brightness: f32, inv_gamma: f32) -> u8 {
    let v = finite_or(channel, 0.0).max(0.0);
    let v = v.powf(inv_gamma) * brightness;
    (clamp01(v) * 255.0 + 0.5) as u8
}
