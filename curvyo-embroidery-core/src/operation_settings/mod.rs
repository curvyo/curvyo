//! An embroidery operation's stored numbers, picks and switches (`specs/0160-embroidery`
//! criteria 6, 20, 35 to 39, 44, 47, 48, 50, 53, 57, 61, 63, 67, `adrs.md` EM5, EM14, EM15,
//! EM19): each field's key, range or choices and default, reading `op_settings` with damage as
//! the default, writing it, and checking a typed value against its range. The spec rows and
//! the numbers each kind reads are in `line`, `fill` and `satin`.

mod fill;
mod line;
mod pattern;
mod satin;

#[cfg(test)]
mod tests;

use curvyo_inkstitch_core::Mm;
use serde_json::{Map, Value};

pub use line::{LetteringTrim, RippleDirection, StitchSide};

use crate::operation::{KEY_THREAD, OpKind, ThreadColour};

/// A field of an operation's numbers (criterion 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    /// Running stitch: Stitch length, 1.0 to 10.0 mm.
    StitchLength,
    /// Running stitch: Repeats 1, 3 or 5.
    Repeats,
    /// Tatami fill: Angle, 0 to 179 degrees.
    Angle,
    /// Tatami fill: Row spacing, 0.10 to 2.00 mm.
    RowSpacing,
    /// Tatami fill: Max stitch, 1.0 to 10.0 mm.
    MaxStitch,
    /// Satin and Satin column: Zigzag spacing, 0.20 to 2.00 mm.
    ZigzagSpacing,
    /// Bean: Repeats 1 to 3, each stitch sewn 2 x Repeats + 1 times (criterion 35).
    BeanRepeats,
    /// Zigzag: Width, 0.3 to 10.0 mm (criterion 37).
    Width,
    /// Zigzag: Spacing peak to peak, 0.4 to 10.0 mm (criterion 37).
    Spacing,
    /// E-stitch: Spacing between base points, 0.5 to 20.0 mm (criterion 47).
    EStitchSpacing,
    /// E-stitch: Width of an arm, 0.5 to 10.0 mm (criterion 47).
    EStitchWidth,
    /// E-stitch: Side, Inside or Outside (criterion 47).
    Side,
    /// Ripple: Lines, 2 to 50 (criterion 48).
    Lines,
    /// Ripple: Spacing between copies, 0.3 to 20.0 mm (criterion 48).
    RippleSpacing,
    /// Ripple: Direction, Inward or Outward (criterion 48).
    Direction,
    /// Satin column: Pull compensation each side, -0.50 to 2.00 mm (criterion 57).
    PullCompensation,
    /// Satin column: Short stitch inset, 0 to 50 % (criterion 57).
    ShortInset,
    /// Satin column: Short stitch distance, 0 to 2.00 mm, 0 off (criterion 57).
    ShortDistance,
    /// Satin column: the centre walk underlay switch (criterion 61).
    CentreWalk,
    /// Satin column: the centre walk's Stitch length, 1.0 to 10.0 mm.
    CentreWalkStitch,
    /// Satin column: the centre walk's Repeats, 1 to 9.
    CentreWalkRepeats,
    /// Satin column: the contour underlay switch.
    Contour,
    /// Satin column: the contour's Stitch length, 1.0 to 10.0 mm.
    ContourStitch,
    /// Satin column: the contour's Inset, -1.00 to 5.00 mm.
    ContourInset,
    /// Satin column: the zigzag underlay switch.
    ZigzagUnderlay,
    /// Satin column: the zigzag underlay's Spacing peak to peak, 0.50 to 10.00 mm.
    ZigzagUnderlaySpacing,
    /// Satin column: the zigzag underlay's Inset, -1.00 to 5.00 mm; half the contour inset until
    /// typed.
    ZigzagUnderlayInset,
    /// Tatami: Staggers, 1 to 20 rows before the stitch ends repeat (criterion 72).
    Staggers,
    /// Tatami: End row spacing, off or 0.10 to 2.00 mm (criterion 72).
    EndRowSpacing,
    /// Fills: Expand, -2.00 to 2.00 mm (criterion 72).
    Expand,
    /// Fills: the underlay switch (criterion 73).
    Underlay,
    /// Fills: the underlay's Angle added to the fill's, 0 to 179 degrees.
    UnderlayAngle,
    /// Fills: the underlay's Row spacing, 0.30 to 5.00 mm.
    UnderlaySpacing,
    /// Fills: the underlay's Inset, -1.00 to 5.00 mm.
    UnderlayInset,
    /// Fills: the underlay's Max stitch, 1.0 to 10.0 mm.
    UnderlayMaxStitch,
    /// Contour: Strategy, Inner to outer, Single spiral or Double spiral (criterion 70).
    ContourStrategy,
    /// Contour: Join, Round or Mitered.
    Join,
    /// Contour: Clockwise, on or off.
    Clockwise,
    /// Guided: Strategy, Copy or Parallel offset (criterion 82).
    GuidedStrategy,
    /// Meander: Pattern, a ported tile's id (criterion 83).
    Pattern,
    /// Meander: Scale, 10 to 400 %.
    Scale,
    /// Meander: Seed, 0 to 9999.
    Seed,
    /// Gradient: From, 0 to 100 % of the rows at the first row (criterion 85).
    From,
    /// Gradient: To, 0 to 100 % at the last row.
    To,
    /// Pattern stitch: Repeat length, 1 to 50 mm; the motif's length until set (criterion 147).
    RepeatLength,
    /// Pattern stitch: Width across the line, 10 to 400 %.
    WidthPct,
    /// Cross stitch: Cell, 1 to 10 mm (criterion 150).
    Cell,
    /// Cross stitch: the grid's Angle, 0 to 89 degrees.
    CrossAngle,
    /// Cross stitch: Coverage, 1 to 100 %.
    Coverage,
    /// Cross stitch: Method, Full X, Half or Upright.
    CrossMethod,
    /// Cross stitch: Repeats, 1 to 3.
    CrossRepeats,
    /// Tartan: Symmetric, on or off (criterion 151).
    Symmetric,
    /// Tartan: Row spacing, 0.2 to 5.0 mm.
    TartanRowSpacing,
    /// Tartan: Stitch length, 1.0 to 10.0 mm, default 3 mm.
    TartanStitchLength,
    /// Satin column: Max width of a letter's column, 1.0 to 12.0 mm (criterion 159).
    MaxWidth,
    /// Lettering: Trim, Between words, Between letters or Never (criterion 188).
    LetteringTrim,
}

/// A spec row: key, raw unit per stored unit, step, min, max, default (raw) and message.
type Row = (&'static str, f64, i32, i32, i32, i32, &'static str);

/// How many fields there are.
const FIELDS: usize = 56;

/// The raw value of a field that has none of its own yet (the zigzag underlay's inset, which
/// follows the contour's until typed).
const UNSET: i32 = i32::MIN;

/// How a field is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A number in `scale` units.
    Number,
    /// One of the words; the raw value is the index.
    Pick(&'static [&'static str]),
    /// `true` or `false`; the raw value is 1 or 0.
    Switch,
}

/// How a field reads: its stored key, kind, raw unit per stored unit, the step, range and
/// default in raw units and its message.
struct Spec {
    kind: Kind,
    key: &'static str,
    scale: f64,
    step: i32,
    min: i32,
    max: i32,
    default: i32,
    message: &'static str,
}

impl Field {
    /// Every field.
    pub const ALL: [Self; FIELDS] = [
        Self::StitchLength,
        Self::Repeats,
        Self::Angle,
        Self::RowSpacing,
        Self::MaxStitch,
        Self::ZigzagSpacing,
        Self::BeanRepeats,
        Self::Width,
        Self::Spacing,
        Self::EStitchSpacing,
        Self::EStitchWidth,
        Self::Side,
        Self::Lines,
        Self::RippleSpacing,
        Self::Direction,
        Self::PullCompensation,
        Self::ShortInset,
        Self::ShortDistance,
        Self::CentreWalk,
        Self::CentreWalkStitch,
        Self::CentreWalkRepeats,
        Self::Contour,
        Self::ContourStitch,
        Self::ContourInset,
        Self::ZigzagUnderlay,
        Self::ZigzagUnderlaySpacing,
        Self::ZigzagUnderlayInset,
        Self::Staggers,
        Self::EndRowSpacing,
        Self::Expand,
        Self::Underlay,
        Self::UnderlayAngle,
        Self::UnderlaySpacing,
        Self::UnderlayInset,
        Self::UnderlayMaxStitch,
        Self::ContourStrategy,
        Self::Join,
        Self::Clockwise,
        Self::GuidedStrategy,
        Self::Pattern,
        Self::Scale,
        Self::Seed,
        Self::From,
        Self::To,
        Self::RepeatLength,
        Self::WidthPct,
        Self::Cell,
        Self::CrossAngle,
        Self::Coverage,
        Self::CrossMethod,
        Self::CrossRepeats,
        Self::Symmetric,
        Self::TartanRowSpacing,
        Self::TartanStitchLength,
        Self::MaxWidth,
        Self::LetteringTrim,
    ];

    const fn spec(self) -> Spec {
        let (key, scale, step, min, max, default, message) = match self {
            Self::Angle
            | Self::RowSpacing
            | Self::MaxStitch
            | Self::Staggers
            | Self::EndRowSpacing
            | Self::Expand
            | Self::Underlay
            | Self::UnderlayAngle
            | Self::UnderlaySpacing
            | Self::UnderlayInset
            | Self::UnderlayMaxStitch
            | Self::ContourStrategy
            | Self::Join
            | Self::Clockwise
            | Self::GuidedStrategy
            | Self::Pattern
            | Self::Scale
            | Self::Seed
            | Self::From
            | Self::To => fill::row(self),
            Self::ZigzagSpacing
            | Self::PullCompensation
            | Self::ShortInset
            | Self::ShortDistance
            | Self::CentreWalk
            | Self::CentreWalkStitch
            | Self::CentreWalkRepeats
            | Self::Contour
            | Self::ContourStitch
            | Self::ContourInset
            | Self::ZigzagUnderlay
            | Self::ZigzagUnderlaySpacing
            | Self::ZigzagUnderlayInset
            | Self::MaxWidth => satin::row(self),
            Self::RepeatLength
            | Self::WidthPct
            | Self::Cell
            | Self::CrossAngle
            | Self::Coverage
            | Self::CrossMethod
            | Self::CrossRepeats
            | Self::Symmetric
            | Self::TartanRowSpacing
            | Self::TartanStitchLength => pattern::row(self),
            _ => line::row(self),
        };
        let kind = match self {
            Self::Side => Kind::Pick(&line::SIDES),
            Self::Direction => Kind::Pick(&line::DIRECTIONS),
            Self::LetteringTrim => Kind::Pick(&line::TRIMS),
            Self::ContourStrategy => Kind::Pick(&fill::STRATEGIES),
            Self::Join => Kind::Pick(&fill::JOINS),
            Self::GuidedStrategy => Kind::Pick(&fill::GUIDED_STRATEGIES),
            Self::Pattern => Kind::Pick(&fill::PATTERNS),
            Self::CrossMethod => Kind::Pick(&pattern::METHODS),
            Self::CentreWalk
            | Self::Contour
            | Self::ZigzagUnderlay
            | Self::Underlay
            | Self::Clockwise
            | Self::Symmetric => Kind::Switch,
            _ => Kind::Number,
        };
        Spec {
            kind,
            key,
            scale,
            step,
            min,
            max,
            default,
            message,
        }
    }

    /// The stored key (`stitch_length_mm`).
    #[must_use]
    pub const fn key(self) -> &'static str {
        self.spec().key
    }

    /// The field of `kind` a stored key names (Running's and Bean's `repeats` differ).
    #[must_use]
    pub fn of(kind: OpKind, key: &str) -> Option<Self> {
        kind.fields().iter().copied().find(|f| f.key() == key)
    }

    /// The raw value of `value` in stored units when it lies on the field's step within its
    /// range: `None` otherwise.
    fn raw(self, value: f64) -> Option<i32> {
        let spec = self.spec();
        let scaled = (value * spec.scale).round();
        if !scaled.is_finite() || scaled < f64::from(spec.min) || scaled > f64::from(spec.max) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation)]
        // invariant: within min..=max, which fit i32
        let raw = scaled as i32;
        (raw - spec.min)
            .checked_rem(spec.step)
            .is_some_and(|r| r == 0)
            .then_some(raw)
    }

    /// Whether the field is a pick of stored words rather than a number.
    #[must_use]
    pub const fn is_pick(self) -> bool {
        matches!(self.spec().kind, Kind::Pick(_))
    }

    /// Whether the field is an on/off switch (an underlay, criterion 61).
    #[must_use]
    pub const fn is_switch(self) -> bool {
        matches!(self.spec().kind, Kind::Switch)
    }

    /// Whether the field is a whole count that a typed fraction does not round to.
    const fn is_count(self) -> bool {
        matches!(
            self,
            Self::Repeats
                | Self::BeanRepeats
                | Self::Lines
                | Self::CentreWalkRepeats
                | Self::Staggers
                | Self::Seed
                | Self::WidthPct
                | Self::Coverage
                | Self::CrossRepeats
        )
    }

    /// The raw value of a stored one: a number on the field's step within its range, one of a
    /// pick's words or a switch's `true` or `false`.
    fn read(self, value: &Value) -> Option<i32> {
        match self.spec().kind {
            Kind::Number => value.as_f64().and_then(|v| self.raw(v)),
            Kind::Pick(choices) => {
                let word = value.as_str()?;
                let at = choices.iter().position(|c| *c == word)?;
                i32::try_from(at).ok()
            }
            Kind::Switch => value.as_bool().map(i32::from),
        }
    }

    /// The stored value of a raw one.
    fn stored(self, raw: i32) -> Value {
        let spec = self.spec();
        match spec.kind {
            Kind::Pick(choices) => usize::try_from(raw)
                .ok()
                .and_then(|i| choices.get(i))
                .map_or(Value::Null, |w| Value::from(*w)),
            Kind::Switch => Value::from(raw == 1),
            Kind::Number if spec.scale > 1.0 => Value::from(f64::from(raw) / spec.scale),
            Kind::Number => Value::from(raw),
        }
    }
}

/// The numbers of one operation (criterion 6); every kind's fields, the kind's own ones used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmbroiderySettings {
    raw: [i32; FIELDS],
}

impl Default for EmbroiderySettings {
    fn default() -> Self {
        Self {
            raw: Field::ALL.map(|f| f.spec().default),
        }
    }
}

impl EmbroiderySettings {
    fn at(self, field: Field) -> i32 {
        self.raw[field as usize]
    }

    fn hundredths(self, field: Field) -> Mm {
        Mm::saturating(f64::from(self.at(field)) / 100.0)
    }

    fn count(self, field: Field, fallback: u8) -> u8 {
        u8::try_from(self.at(field)).unwrap_or(fallback)
    }

    /// The stored value of `field` (`2.5`, `"inside"`, `true`), as [`Self::write`] stores it; a
    /// zigzag underlay inset not yet typed shows half the contour inset.
    #[must_use]
    pub fn value(self, field: Field) -> Value {
        if field == Field::ZigzagUnderlayInset && self.at(field) == UNSET {
            return Value::from(self.zigzag_underlay_inset().get());
        }
        if self.at(field) == UNSET {
            return Value::Null;
        }
        field.stored(self.at(field))
    }

    /// The settings with `field` set to the stored `value` (`0.4`, `true`); `None` when it does
    /// not read as the field's (a fabric's value, `adrs.md` EM24).
    pub(crate) fn with_stored(self, field: Field, value: &Value) -> Option<Self> {
        let raw = field.read(value)?;
        let mut out = self;
        out.raw[field as usize] = raw;
        Some(out)
    }

    /// The numbers of `kind` and the thread colour stored in `stored`: a missing value reads as
    /// its default, a damaged one (no number, off the step, out of range, no "#RRGGBB") as its
    /// default and counted (EM5). No stored colour reads as black.
    #[must_use]
    pub fn read(kind: OpKind, stored: &Map<String, Value>) -> (Self, ThreadColour, usize) {
        let mut settings = Self::default();
        let mut damaged = 0;
        for &field in kind.fields() {
            let Some(value) = stored.get(field.key()) else {
                continue;
            };
            match field.read(value) {
                Some(raw) => settings.raw[field as usize] = raw,
                None => damaged += 1,
            }
        }
        let thread = match stored.get(KEY_THREAD) {
            None => ThreadColour::default(),
            Some(value) => value
                .as_str()
                .and_then(ThreadColour::parse)
                .unwrap_or_else(|| {
                    damaged += 1;
                    ThreadColour::default()
                }),
        };
        (settings, thread, damaged)
    }

    /// The `op_settings` map of `kind` with the thread colour; a field without a value of its
    /// own (the zigzag underlay inset before it is typed) is left out.
    #[must_use]
    pub fn write(self, kind: OpKind, thread: ThreadColour) -> Map<String, Value> {
        let mut map = Map::new();
        for &field in kind.fields() {
            if self.at(field) != UNSET {
                map.insert(field.key().to_owned(), field.stored(self.at(field)));
            }
        }
        map.insert(KEY_THREAD.to_owned(), Value::from(thread.hex()));
        map
    }
}

/// The settings `settings` with the field `key` set to the typed `text`, or the field message
/// (`ux-notes.md` 10).
///
/// # Errors
/// The message to show when the text is no number, off the field's step or out of range, or the
/// field is not one of `kind`'s.
pub fn edit_setting(
    kind: OpKind,
    settings: EmbroiderySettings,
    key: &str,
    text: &str,
) -> Result<EmbroiderySettings, String> {
    let field =
        Field::of(kind, key).ok_or_else(|| format!("{} has no such number.", kind.label()))?;
    let spec = field.spec();
    if field == Field::EndRowSpacing && matches!(text.trim(), "true" | "false") {
        return Ok(settings.with_end_row_spacing(text.trim() == "true"));
    }
    let raw = match spec.kind {
        Kind::Pick(_) => field.read(&Value::from(text.trim())),
        Kind::Switch => match text.trim() {
            "true" => Some(1),
            "false" => Some(0),
            _ => None,
        },
        Kind::Number => {
            let value: f64 = text
                .trim()
                .parse()
                .map_err(|_| "Enter a number.".to_owned())?;
            // A typed value is taken at the field's precision (Stitch length 2.56 is 2.6); From
            // and To round half to even (`adrs.md` EM22).
            let step = f64::from(spec.step) / spec.scale;
            let snapped = if matches!(field, Field::From | Field::To) {
                value.round_ties_even()
            } else if field.is_count() {
                value
            } else {
                (value / step).round() * step
            };
            field.raw(snapped)
        }
    }
    .ok_or_else(|| spec.message.to_owned())?;
    let mut out = settings;
    out.raw[field as usize] = raw;
    Ok(out)
}
