//! The fills' fields (`specs/0160-embroidery` criteria 6, 70, 72, 73, `adrs.md` EM20): their
//! spec rows and the numbers Tatami and Contour read.

use curvyo_inkstitch_core::{
    Angle, Circular, ContourFill, ContourStrategy, FillUnderlay, Guided, Join, Meander, Mm, Offset,
    Tatami,
};

use super::{EmbroiderySettings, Field, Row, UNSET};

/// Contour's stored Strategy words, in pick order.
pub(super) const STRATEGIES: [&str; 3] = ["inner_to_outer", "single_spiral", "double_spiral"];
/// Contour's stored Join words, in pick order (upstream's Beveled is left out).
pub(super) const JOINS: [&str; 2] = ["round", "miter"];
/// Guided's stored Strategy words, in pick order (upstream's Buffer is left out).
pub(super) const GUIDED_STRATEGIES: [&str; 2] = ["copy", "parallel_offset"];
/// Meander's stored Pattern words: the ported tiles' ids, the default first (`adrs.md` EM23).
pub(super) const PATTERNS: [&str; 2] = ["hexagon", "diamond-square"];

/// The spec row of a fill field: key, scale, step, min, max, default and message; lengths are
/// raw hundredths of a mm, angles whole degrees, picks an index and switches 0 or 1.
pub(super) const fn row(field: Field) -> Row {
    match field {
        Field::Angle => ("angle_deg", 1.0, 1, 0, 179, 0, "Angle is 0 to 179°."),
        Field::RowSpacing => (
            "row_spacing_mm",
            100.0,
            1,
            10,
            200,
            25,
            "Row spacing is 0.10 to 2.00 mm.",
        ),
        Field::Staggers => ("staggers", 1.0, 1, 1, 20, 4, "Staggers is 1 to 20."),
        Field::EndRowSpacing => (
            "end_row_spacing_mm",
            100.0,
            1,
            10,
            200,
            UNSET,
            "End row spacing is 0.10 to 2.00 mm.",
        ),
        Field::Expand => (
            "expand_mm",
            100.0,
            1,
            -200,
            200,
            0,
            "Expand is -2.00 to 2.00 mm.",
        ),
        Field::Underlay => ("underlay", 1.0, 1, 0, 1, 0, "Underlay is on or off."),
        Field::UnderlayAngle => (
            "underlay_angle_deg",
            1.0,
            1,
            0,
            179,
            90,
            "Angle is 0 to 179°.",
        ),
        Field::UnderlaySpacing => (
            "underlay_spacing_mm",
            100.0,
            1,
            30,
            500,
            75,
            "Row spacing is 0.30 to 5.00 mm.",
        ),
        Field::UnderlayInset => (
            "underlay_inset_mm",
            100.0,
            1,
            -100,
            500,
            0,
            "Inset is -1.00 to 5.00 mm.",
        ),
        Field::UnderlayMaxStitch => (
            "underlay_max_stitch_mm",
            100.0,
            10,
            100,
            1_000,
            300,
            "Max stitch is 1.0 to 10.0 mm.",
        ),
        Field::ContourStrategy => ("strategy", 1.0, 1, 0, 2, 0, "Pick a strategy."),
        Field::Join => ("join", 1.0, 1, 0, 1, 0, "Pick a join."),
        Field::Clockwise => ("clockwise", 1.0, 1, 0, 1, 1, "Clockwise is on or off."),
        Field::GuidedStrategy => ("strategy", 1.0, 1, 0, 1, 0, "Pick a strategy."),
        Field::Pattern => ("pattern", 1.0, 1, 0, 1, 0, "Pick a pattern."),
        Field::Scale => ("scale_pct", 1.0, 1, 10, 400, 100, "Scale is 10 to 400 %."),
        Field::Seed => ("seed", 1.0, 1, 0, 9_999, 0, "Seed is 0 to 9999."),
        Field::From => ("from_pct", 1.0, 1, 0, 100, 100, "From is 0 to 100 %."),
        Field::To => ("to_pct", 1.0, 1, 0, 100, 0, "To is 0 to 100 %."),
        // Max stitch; the other families' fields have their rows in `line` and `satin`.
        _ => (
            "max_stitch_mm",
            100.0,
            10,
            100,
            1_000,
            300,
            "Max stitch is 1.0 to 10.0 mm.",
        ),
    }
}

impl EmbroiderySettings {
    /// Tatami fill: the row angle.
    #[must_use]
    pub fn angle(self) -> Angle {
        Angle::from_degrees(f64::from(self.at(Field::Angle))).unwrap_or_default()
    }

    /// Tatami fill: the angle in whole degrees.
    #[must_use]
    pub fn angle_degrees(self) -> u16 {
        u16::try_from(self.at(Field::Angle)).unwrap_or(0)
    }

    /// Tatami fill: the row spacing.
    #[must_use]
    pub fn row_spacing(self) -> Mm {
        self.hundredths(Field::RowSpacing)
    }

    /// Tatami fill: the longest stitch along a row.
    #[must_use]
    pub fn max_stitch(self) -> Mm {
        self.hundredths(Field::MaxStitch)
    }

    /// Tatami: the end row spacing, `None` while off (criterion 72).
    #[must_use]
    pub fn end_row_spacing(self) -> Option<Mm> {
        (self.at(Field::EndRowSpacing) != UNSET).then(|| self.hundredths(Field::EndRowSpacing))
    }

    /// The settings with End row spacing switched on or off; switched on from off it starts at
    /// twice the row spacing, at most 2 mm (Proposal, criterion 75).
    #[must_use]
    pub(super) fn with_end_row_spacing(self, on: bool) -> Self {
        let mut out = self;
        let at = Field::EndRowSpacing as usize;
        if !on {
            out.raw[at] = UNSET;
        } else if out.raw[at] == UNSET {
            out.raw[at] = (self.at(Field::RowSpacing) * 2).min(200);
        }
        out
    }

    /// Fills: how far the area is grown (negative: shrunk) before it is filled (criterion 72).
    #[must_use]
    pub fn expand(self) -> Offset {
        Offset::new(f64::from(self.at(Field::Expand)) / 100.0).unwrap_or_default()
    }

    /// Tatami: the numbers the port sews (criteria 8, 72).
    #[must_use]
    pub fn tatami(self) -> Tatami {
        Tatami {
            angle: self.angle(),
            row_spacing: self.row_spacing(),
            end_row_spacing: self.end_row_spacing(),
            max_stitch: self.max_stitch(),
            staggers: self.count(Field::Staggers, 4),
        }
    }

    /// Fills: the rows before the stagger repeats.
    #[must_use]
    pub fn staggers(self) -> u8 {
        self.count(Field::Staggers, 4)
    }

    /// Fills: whether the underlay is on (criterion 73).
    #[must_use]
    pub fn underlay_on(self) -> bool {
        self.at(Field::Underlay) == 1
    }

    /// Fills: how far the area is shrunk for the underlay.
    #[must_use]
    pub fn underlay_inset(self) -> Offset {
        Offset::new(f64::from(self.at(Field::UnderlayInset)) / 100.0).unwrap_or_default()
    }

    /// Fills: the underlay of a fill whose rows run at `fill_degrees`, `None` while off
    /// (criterion 73: its angle counts from the fill's).
    #[must_use]
    pub fn fill_underlay(self, fill_degrees: i32) -> Option<FillUnderlay> {
        self.underlay_on().then(|| FillUnderlay {
            angle: Angle::from_degrees(f64::from(fill_degrees + self.at(Field::UnderlayAngle)))
                .unwrap_or_default(),
            row_spacing: self.hundredths(Field::UnderlaySpacing),
            max_stitch: self.hundredths(Field::UnderlayMaxStitch),
        })
    }

    /// Contour: the numbers the port sews (criterion 70).
    #[must_use]
    pub fn contour(self) -> ContourFill {
        ContourFill {
            row_spacing: self.row_spacing(),
            stitch_length: self.stitch_length(),
            strategy: match self.at(Field::ContourStrategy) {
                1 => ContourStrategy::SingleSpiral,
                2 => ContourStrategy::DoubleSpiral,
                _ => ContourStrategy::InnerToOuter,
            },
            join: if self.at(Field::Join) == 1 {
                Join::Miter
            } else {
                Join::Round
            },
            clockwise: self.at(Field::Clockwise) == 1,
        }
    }

    /// Guided: whether the rows are copies of the guide (else parallel offsets, criterion 82).
    #[must_use]
    pub fn guided_copy(self) -> bool {
        self.at(Field::GuidedStrategy) == 0
    }

    /// Guided: the numbers the port sews.
    #[must_use]
    pub fn guided(self) -> Guided {
        Guided {
            row_spacing: self.row_spacing(),
            max_stitch: self.max_stitch(),
            staggers: self.staggers(),
        }
    }

    /// Meander: the index of its tile in `meander_tiles()` (criterion 83).
    #[must_use]
    pub fn pattern(self) -> usize {
        usize::try_from(self.at(Field::Pattern)).unwrap_or(0)
    }

    /// Meander: the scale in whole percent.
    #[must_use]
    pub fn scale_pct(self) -> u16 {
        u16::try_from(self.at(Field::Scale)).unwrap_or(100)
    }

    /// Meander: the seed of its walk.
    #[must_use]
    pub fn seed(self) -> u32 {
        u32::try_from(self.at(Field::Seed)).unwrap_or(0)
    }

    /// The settings with the Seed set to the next value, 0 after 9999 (criterion 88, "New seed").
    #[must_use]
    pub fn next_seed(self) -> Self {
        let mut out = self;
        out.raw[Field::Seed as usize] = (self.at(Field::Seed) + 1) % 10_000;
        out
    }

    /// Meander: the numbers the port sews.
    #[must_use]
    pub fn meander(self) -> Meander {
        Meander {
            scale: f64::from(self.at(Field::Scale)) / 100.0,
            angle: self.angle(),
            stitch_length: self.stitch_length(),
            seed: self.seed(),
        }
    }

    /// Circular: the numbers the port sews (criterion 84).
    #[must_use]
    pub fn circular(self) -> Circular {
        Circular {
            row_spacing: self.row_spacing(),
            end_row_spacing: self.end_row_spacing(),
            stitch_length: self.stitch_length(),
        }
    }

    /// Gradient: From and To in whole percent (criterion 85).
    #[must_use]
    pub fn from_to(self) -> (i64, i64) {
        (
            i64::from(self.at(Field::From)),
            i64::from(self.at(Field::To)),
        )
    }
}
