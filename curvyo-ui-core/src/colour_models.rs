//! The colour models of the Picker tab's value fields (`specs/0022-color-management` criteria 83 to
//! 86, UX notes U29): RGB, HSL, HSV and CMYK. Each model reads a colour as up to four values in the
//! fields' units and makes the 8-bit colour of such values back. The fields show whole numbers; the
//! unrounded values are what an edit keeps for the other fields. A grey or black has no hue, so the
//! hue and saturation fields keep the last values (criterion 85).

use curvyo_document_core::Color;

use crate::colour_cmyk::{CmykProfile, plain_cmyk, plain_rgb};
use crate::colour_hsv::{hsv_to_rgb, rgb_to_hsv};

/// A model of the Picker tab's strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColourModel {
    /// Red, green, blue, 0 to 255.
    #[default]
    Rgb,
    /// Hue, saturation, lightness.
    Hsl,
    /// Hue, saturation, value.
    Hsv,
    /// Cyan, magenta, yellow, key.
    Cmyk,
}

/// One value field of a model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    /// The one letter inside the field's left edge.
    pub label: char,
    /// The word of the accessible name ("red": "Stroke red").
    pub word: &'static str,
    /// The unit at the right of the value: `""`, `"°"` or `"%"`.
    pub unit: &'static str,
    /// The largest value; the smallest is 0.
    pub max: f64,
}

const RGB: [Field; 3] = [
    Field {
        label: 'R',
        word: "red",
        unit: "",
        max: 255.0,
    },
    Field {
        label: 'G',
        word: "green",
        unit: "",
        max: 255.0,
    },
    Field {
        label: 'B',
        word: "blue",
        unit: "",
        max: 255.0,
    },
];
const HSL: [Field; 3] = [
    Field {
        label: 'H',
        word: "hue",
        unit: "°",
        max: 360.0,
    },
    Field {
        label: 'S',
        word: "saturation",
        unit: "%",
        max: 100.0,
    },
    Field {
        label: 'L',
        word: "lightness",
        unit: "%",
        max: 100.0,
    },
];
const HSV: [Field; 3] = [
    Field {
        label: 'H',
        word: "hue",
        unit: "°",
        max: 360.0,
    },
    Field {
        label: 'S',
        word: "saturation",
        unit: "%",
        max: 100.0,
    },
    Field {
        label: 'V',
        word: "value",
        unit: "%",
        max: 100.0,
    },
];
const CMYK: [Field; 4] = [
    Field {
        label: 'C',
        word: "cyan",
        unit: "%",
        max: 100.0,
    },
    Field {
        label: 'M',
        word: "magenta",
        unit: "%",
        max: 100.0,
    },
    Field {
        label: 'Y',
        word: "yellow",
        unit: "%",
        max: 100.0,
    },
    Field {
        label: 'K',
        word: "black",
        unit: "%",
        max: 100.0,
    },
];

impl ColourModel {
    /// The model named `name` (`"rgb"`, `"hsl"`, `"hsv"`, `"cmyk"`).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "rgb" => Some(Self::Rgb),
            "hsl" => Some(Self::Hsl),
            "hsv" => Some(Self::Hsv),
            "cmyk" => Some(Self::Cmyk),
            _ => None,
        }
    }

    /// The model's name as the strip sends it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rgb => "rgb",
            Self::Hsl => "hsl",
            Self::Hsv => "hsv",
            Self::Cmyk => "cmyk",
        }
    }

    /// The fields in reading order: three, four for CMYK.
    #[must_use]
    pub fn fields(self) -> &'static [Field] {
        match self {
            Self::Rgb => &RGB,
            Self::Hsl => &HSL,
            Self::Hsv => &HSV,
            Self::Cmyk => &CMYK,
        }
    }
}

/// The hue and saturations a grey keeps showing: those of the last colour that had a hue.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ModelMemory {
    /// Degrees.
    pub hue: f64,
    /// HSL saturation, percent.
    pub saturation_hsl: f64,
    /// HSV saturation, percent.
    pub saturation_hsv: f64,
}

impl ModelMemory {
    /// Takes the hue and saturations of `color` when it has a hue.
    pub fn remember(&mut self, color: Color) {
        let hsv = rgb_to_hsv(color);
        if let Some(hue) = hsv.hue {
            self.hue = hue;
            self.saturation_hsv = hsv.saturation * 100.0;
            self.saturation_hsl = rgb_to_hsl(color).1 * 100.0;
        }
    }
}

/// Hue (degrees, `None` for a grey), saturation and lightness of `color`, each saturation and
/// lightness in `[0, 1]`.
fn rgb_to_hsl(color: Color) -> (Option<f64>, f64, f64) {
    let hsv = rgb_to_hsv(color);
    let lightness = hsv.value * (1.0 - hsv.saturation / 2.0);
    let saturation = if lightness <= 0.0 || lightness >= 1.0 {
        0.0
    } else {
        (hsv.value - lightness) / lightness.min(1.0 - lightness)
    };
    (hsv.hue, saturation, lightness)
}

fn hsl_to_rgb(hue: f64, saturation: f64, lightness: f64) -> Color {
    let s = saturation.clamp(0.0, 1.0);
    let l = lightness.clamp(0.0, 1.0);
    let value = l + s * l.min(1.0 - l);
    let sv = if value > 0.0 {
        2.0 * (1.0 - l / value)
    } else {
        0.0
    };
    hsv_to_rgb(hue, sv, value)
}

/// The values of `color` in the fields of `model`, unrounded, in the fields' units. With `shown`, a
/// colour without a hue shows the hue and saturation `memory` holds (criterion 85); without it,
/// the saturation is the colour's own (0) and the hue the remembered one, the base of an edit of
/// another field. CMYK reads through `profile` when there is one, else by the plain formula.
#[must_use]
pub fn fields_of(
    model: ColourModel,
    color: Color,
    profile: Option<&CmykProfile>,
    memory: &ModelMemory,
    shown: bool,
) -> [f64; 4] {
    match model {
        ColourModel::Rgb => [
            f64::from(color.r),
            f64::from(color.g),
            f64::from(color.b),
            0.0,
        ],
        ColourModel::Hsl | ColourModel::Hsv => {
            let hsl = model == ColourModel::Hsl;
            let (hue, saturation, third) = if hsl {
                rgb_to_hsl(color)
            } else {
                let h = rgb_to_hsv(color);
                (h.hue, h.saturation, h.value)
            };
            if let Some(hue) = hue {
                [hue, saturation * 100.0, third * 100.0, 0.0]
            } else {
                let kept = if hsl {
                    memory.saturation_hsl
                } else {
                    memory.saturation_hsv
                };
                [
                    memory.hue,
                    if shown { kept } else { 0.0 },
                    third * 100.0,
                    0.0,
                ]
            }
        }
        ColourModel::Cmyk => {
            let cmyk = profile.map_or_else(|| plain_cmyk(color), |p| p.cmyk_of(color));
            cmyk.map(|v| v * 100.0)
        }
    }
}

/// The 8-bit colour of `values` in the fields of `model`.
#[must_use]
pub fn colour_of(model: ColourModel, values: [f64; 4], profile: Option<&CmykProfile>) -> Color {
    let v = values.map(|x| if x.is_finite() { x } else { 0.0 });
    match model {
        ColourModel::Rgb => {
            let byte = |x: f64| crate::colour_cmyk::unit_byte(x / 255.0);
            Color {
                r: byte(v[0]),
                g: byte(v[1]),
                b: byte(v[2]),
            }
        }
        ColourModel::Hsv => hsv_to_rgb(v[0], v[1] / 100.0, v[2] / 100.0),
        ColourModel::Hsl => hsl_to_rgb(v[0], v[1] / 100.0, v[2] / 100.0),
        ColourModel::Cmyk => {
            let cmyk = v.map(|x| (x / 100.0).clamp(0.0, 1.0));
            profile.map_or_else(|| plain_rgb(cmyk), |p| p.rgb_of(cmyk))
        }
    }
}

/// What a typed text of a field reads as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldText {
    /// A number within the field's range, rounded to a whole number.
    Value(f64),
    /// Not a number.
    NotANumber,
    /// A number outside the field's range.
    OutOfRange,
}

/// Reads the text typed into field `index` of `model`: an optional unit (`°`, `%`) and spaces are
/// ignored; a decimal comma reads as a point; the value is rounded to a whole number.
#[must_use]
pub fn field_text(model: ColourModel, index: usize, text: &str) -> FieldText {
    let Some(field) = model.fields().get(index) else {
        return FieldText::NotANumber;
    };
    let cleaned: String = text
        .trim()
        .trim_end_matches(['°', '%'])
        .trim()
        .replace(',', ".");
    match cleaned.parse::<f64>() {
        Ok(v) if v.is_finite() && (0.0..=field.max).contains(&v.round()) => {
            FieldText::Value(v.round())
        }
        Ok(v) if v.is_finite() => FieldText::OutOfRange,
        _ => FieldText::NotANumber,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> impl Iterator<Item = Color> {
        (0..=255u8).step_by(17).flat_map(|r| {
            (0..=255u8)
                .step_by(17)
                .flat_map(move |g| (0..=255u8).step_by(17).map(move |b| Color { r, g, b }))
        })
    }

    #[test]
    fn hsl_and_hsv_return_every_sampled_colour_exactly() {
        let memory = ModelMemory::default();
        for c in cube() {
            for model in [
                ColourModel::Hsl,
                ColourModel::Hsv,
                ColourModel::Rgb,
                ColourModel::Cmyk,
            ] {
                let values = fields_of(model, c, None, &memory, false);
                assert_eq!(colour_of(model, values, None), c, "{model:?} {c:?}");
            }
        }
    }

    #[test]
    fn a_grey_shows_the_last_hue_and_saturation_but_edits_from_zero_saturation() {
        let mut memory = ModelMemory::default();
        let red = Color {
            r: 200,
            g: 30,
            b: 30,
        };
        memory.remember(red);
        let grey = Color {
            r: 90,
            g: 90,
            b: 90,
        };
        memory.remember(grey);
        for model in [ColourModel::Hsv, ColourModel::Hsl] {
            let red_values = fields_of(model, red, None, &memory, true);
            let shown = fields_of(model, grey, None, &memory, true);
            assert_eq!(
                (shown[0], shown[1]),
                (red_values[0], red_values[1]),
                "{model:?}"
            );
            let base = fields_of(model, grey, None, &memory, false);
            assert_eq!(base[1], 0.0);
            assert_eq!(
                colour_of(model, base, None),
                grey,
                "an edit of another field keeps a grey grey"
            );
        }
    }

    #[test]
    fn the_known_values_of_a_few_colours() {
        let m = ModelMemory::default();
        let v = fields_of(
            ColourModel::Hsl,
            Color { r: 255, g: 0, b: 0 },
            None,
            &m,
            false,
        );
        assert_eq!([v[0], v[1], v[2]], [0.0, 100.0, 50.0]);
        let v = fields_of(
            ColourModel::Hsv,
            Color {
                r: 0,
                g: 255,
                b: 255,
            },
            None,
            &m,
            false,
        );
        assert_eq!([v[0], v[1], v[2]], [180.0, 100.0, 100.0]);
        let v = fields_of(
            ColourModel::Cmyk,
            Color { r: 255, g: 0, b: 0 },
            None,
            &m,
            false,
        );
        assert_eq!(v, [0.0, 100.0, 100.0, 0.0]);
    }

    #[test]
    fn typed_text_is_rounded_and_refused_outside_the_range() {
        let h = ColourModel::Hsl;
        assert_eq!(field_text(h, 0, "215°"), FieldText::Value(215.0));
        assert_eq!(field_text(h, 1, " 40,6 % "), FieldText::Value(41.0));
        assert_eq!(field_text(h, 0, "361"), FieldText::OutOfRange);
        assert_eq!(field_text(h, 1, "-1"), FieldText::OutOfRange);
        assert_eq!(field_text(h, 1, "abc"), FieldText::NotANumber);
        assert_eq!(
            field_text(ColourModel::Rgb, 0, "255"),
            FieldText::Value(255.0)
        );
        assert_eq!(
            field_text(ColourModel::Rgb, 0, "256"),
            FieldText::OutOfRange
        );
    }
}
