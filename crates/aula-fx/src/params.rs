use aula_proto::Rgb;

/// A parameter value, tagged so the UI can build the right editor
/// from a [`ParamDescriptor`] without knowing the effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamValue {
    Float(f32),
    Int(i64),
    Bool(bool),
    Color(Rgb),
}

/// What kind of editor a parameter needs. `min`/`max` on the
/// descriptor bound the numeric kinds; colors and bools ignore them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    Float,
    Int,
    Bool,
    Color,
}

/// One editable parameter of an effect (or of the engine master).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamDescriptor {
    pub name: &'static str,
    pub label: &'static str,
    pub kind: ParamKind,
    pub min: f32,
    pub max: f32,
    pub default: ParamValue,
}

impl ParamDescriptor {
    pub const fn float(
        name: &'static str,
        label: &'static str,
        min: f32,
        max: f32,
        default: f32,
    ) -> ParamDescriptor {
        ParamDescriptor {
            name,
            label,
            kind: ParamKind::Float,
            min,
            max,
            default: ParamValue::Float(default),
        }
    }

    pub const fn int(
        name: &'static str,
        label: &'static str,
        min: i64,
        max: i64,
        default: i64,
    ) -> ParamDescriptor {
        ParamDescriptor {
            name,
            label,
            kind: ParamKind::Int,
            min: min as f32,
            max: max as f32,
            default: ParamValue::Int(default),
        }
    }

    pub const fn bool(name: &'static str, label: &'static str, default: bool) -> ParamDescriptor {
        ParamDescriptor {
            name,
            label,
            kind: ParamKind::Bool,
            min: 0.0,
            max: 1.0,
            default: ParamValue::Bool(default),
        }
    }

    pub const fn color(name: &'static str, label: &'static str, default: Rgb) -> ParamDescriptor {
        ParamDescriptor {
            name,
            label,
            kind: ParamKind::Color,
            min: 0.0,
            max: 1.0,
            default: ParamValue::Color(default),
        }
    }

    /// Clamp a float value into this descriptor's range.
    pub fn clamp_float(self, v: f32) -> f32 {
        let v = if v.is_finite() { v } else { 0.0 };
        v.clamp(self.min, self.max)
    }

    pub fn clamp_int(self, v: i64) -> i64 {
        let lo = self.min as i64;
        let hi = self.max as i64;
        v.clamp(lo, hi)
    }
}
