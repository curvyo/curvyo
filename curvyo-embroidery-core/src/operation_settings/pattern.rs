//! The pattern kinds' fields (`specs/0160-embroidery` criteria 147, 150, 151): their spec rows and
//! the numbers Pattern stitch, Cross stitch and Tartan read.

use curvyo_inkstitch_core::{Angle, CrossMethod, Mm};

use super::{EmbroiderySettings, Field, Row, UNSET};

/// Cross stitch's stored Method words, in pick order.
pub(super) const METHODS: [&str; 3] = ["full", "half", "upright"];

/// The spec row of a pattern field: key, scale, step, min, max, default and message; lengths are
/// raw tenths or hundredths of a mm, percentages and angles whole, picks an index and switches 0
/// or 1.
pub(super) const fn row(field: Field) -> Row {
    match field {
        // Unset until a motif is set: the motif's own length, clamped (criterion 147).
        Field::RepeatLength => (
            "repeat_length_mm",
            10.0,
            1,
            10,
            500,
            UNSET,
            "Repeat length is 1 to 50 mm.",
        ),
        Field::WidthPct => ("width_pct", 1.0, 1, 10, 400, 100, "Width is 10 to 400 %."),
        Field::Cell => ("cell_mm", 10.0, 1, 10, 100, 30, "Cell is 1 to 10 mm."),
        Field::CrossAngle => ("angle_deg", 1.0, 1, 0, 89, 0, "Angle is 0 to 89°."),
        Field::Coverage => (
            "coverage_pct",
            1.0,
            1,
            1,
            100,
            50,
            "Coverage is 1 to 100 %.",
        ),
        Field::CrossMethod => (
            "method",
            1.0,
            1,
            0,
            2,
            0,
            "Method is Full X, Half or Upright.",
        ),
        Field::CrossRepeats => ("repeats", 1.0, 1, 1, 3, 1, "Repeats is 1 to 3."),
        Field::Symmetric => ("symmetric", 1.0, 1, 0, 1, 1, "Symmetric is on or off."),
        Field::TartanRowSpacing => (
            "row_spacing_mm",
            100.0,
            10,
            20,
            500,
            60,
            "Row spacing is 0.2 to 5.0 mm.",
        ),
        _ => (
            "stitch_length_mm",
            100.0,
            10,
            100,
            1_000,
            300,
            "Stitch length is 1.0 to 10.0 mm.",
        ),
    }
}

impl EmbroiderySettings {
    /// A Pattern stitch's Repeat length, `None` until one is set (criterion 147).
    #[must_use]
    pub fn repeat_length(self) -> Option<Mm> {
        let raw = self.at(Field::RepeatLength);
        (raw != UNSET).then(|| Mm::saturating(f64::from(raw) / 10.0))
    }

    /// A Pattern stitch's Width across the line, as a factor (1.0 is 100 %).
    #[must_use]
    pub fn width_factor(self) -> f64 {
        f64::from(self.at(Field::WidthPct)) / 100.0
    }

    /// A Cross stitch's numbers in the port's terms (criterion 150, `adrs.md` EM50), its grid at
    /// `origin`.
    #[must_use]
    pub fn cross_stitch(self, origin: kurbo::Point) -> curvyo_inkstitch_core::CrossStitch {
        curvyo_inkstitch_core::CrossStitch {
            cell: Mm::saturating(f64::from(self.at(Field::Cell)) / 10.0),
            angle: Angle::from_degrees(f64::from(self.at(Field::CrossAngle))).unwrap_or_default(),
            coverage: f64::from(self.at(Field::Coverage)),
            method: match self.at(Field::CrossMethod) {
                1 => CrossMethod::Half,
                2 => CrossMethod::Upright,
                _ => CrossMethod::Full,
            },
            repeats: self.count(Field::CrossRepeats, 1),
            origin,
        }
    }

    /// Whether a Tartan's sett is mirrored at its last stripe (criterion 151).
    #[must_use]
    pub fn symmetric(self) -> bool {
        self.at(Field::Symmetric) == 1
    }

    /// A Tartan's Row spacing.
    #[must_use]
    pub fn tartan_row_spacing(self) -> Mm {
        self.hundredths(Field::TartanRowSpacing)
    }

    /// A Tartan's Stitch length.
    #[must_use]
    pub fn tartan_stitch_length(self) -> Mm {
        self.hundredths(Field::TartanStitchLength)
    }
}
