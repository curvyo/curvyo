//! The satins' fields (`specs/0160-embroidery` criteria 6, 57, 61, `adrs.md` EM19): their spec
//! rows and the numbers Satin and Satin column read.

use curvyo_inkstitch_core::{
    CentreWalk, ContourUnderlay, Mm, Offset, SatinColumnSettings, ZigzagUnderlay,
};

use super::{EmbroiderySettings, Field, Row};

/// The spec row of a satin field: key, scale, step, min, max, default and message; lengths are
/// raw hundredths of a mm (Max width tenths), the inset whole percent, switches 0 or 1.
pub(super) const fn row(field: Field) -> Row {
    match field {
        Field::PullCompensation => (
            "pull_comp_mm",
            100.0,
            1,
            -50,
            200,
            0,
            "Pull compensation is -0.50 to 2.00 mm.",
        ),
        Field::ShortInset => ("short_inset_pct", 1.0, 1, 0, 50, 15, "Inset is 0 to 50 %."),
        Field::ShortDistance => (
            "short_distance_mm",
            100.0,
            1,
            0,
            200,
            25,
            "Distance is 0 to 2.00 mm.",
        ),
        Field::CentreWalk => ("centre_walk", 1.0, 1, 0, 1, 0, "Centre walk is on or off."),
        Field::CentreWalkStitch => (
            "centre_walk_stitch_mm",
            100.0,
            10,
            100,
            1_000,
            300,
            "Stitch length is 1.0 to 10.0 mm.",
        ),
        Field::CentreWalkRepeats => ("centre_walk_repeats", 1.0, 1, 1, 9, 2, "Repeats is 1 to 9."),
        Field::Contour => ("contour", 1.0, 1, 0, 1, 0, "Contour is on or off."),
        Field::ContourStitch => (
            "contour_stitch_mm",
            100.0,
            10,
            100,
            1_000,
            300,
            "Stitch length is 1.0 to 10.0 mm.",
        ),
        Field::ContourInset => (
            "contour_inset_mm",
            100.0,
            1,
            -100,
            500,
            40,
            "Inset is -1.00 to 5.00 mm.",
        ),
        Field::ZigzagUnderlay => ("zigzag_underlay", 1.0, 1, 0, 1, 0, "Zigzag is on or off."),
        Field::ZigzagUnderlaySpacing => (
            "zigzag_underlay_spacing_mm",
            100.0,
            1,
            50,
            1_000,
            300,
            "Spacing is 0.50 to 10.00 mm.",
        ),
        Field::ZigzagUnderlayInset => (
            "zigzag_underlay_inset_mm",
            100.0,
            1,
            -100,
            500,
            super::UNSET,
            "Inset is -1.00 to 5.00 mm.",
        ),
        Field::MaxWidth => (
            "max_width_mm",
            10.0,
            1,
            10,
            120,
            80,
            "Max width is 1 to 12 mm.",
        ),
        // Zigzag spacing; the other families' fields have their rows in `line` and `fill`.
        _ => (
            "zigzag_spacing_mm",
            100.0,
            1,
            20,
            200,
            40,
            "Zigzag spacing is 0.20 to 2.00 mm.",
        ),
    }
}

impl EmbroiderySettings {
    /// Satin and Satin column: the zigzag spacing.
    #[must_use]
    pub fn zigzag_spacing(self) -> Mm {
        self.hundredths(Field::ZigzagSpacing)
    }

    fn offset(self, field: Field) -> Offset {
        Offset::new(f64::from(self.at(field)) / 100.0).unwrap_or_default()
    }

    fn on(self, field: Field) -> bool {
        self.at(field) == 1
    }

    /// Satin column: the widest a letter's column is sewn (criterion 159).
    #[must_use]
    pub fn max_width(self) -> Mm {
        Mm::saturating(f64::from(self.at(Field::MaxWidth)) / 10.0)
    }

    /// Satin column: the pull compensation each side.
    #[must_use]
    pub fn pull_compensation(self) -> Offset {
        self.offset(Field::PullCompensation)
    }

    /// Satin column: the zigzag underlay's inset, half the contour inset until typed
    /// (criterion 61).
    #[must_use]
    pub fn zigzag_underlay_inset(self) -> Offset {
        if self.at(Field::ZigzagUnderlayInset) == super::UNSET {
            Offset::new(self.offset(Field::ContourInset).get() / 2.0).unwrap_or_default()
        } else {
            self.offset(Field::ZigzagUnderlayInset)
        }
    }

    /// Which underlays are on: centre walk, contour, zigzag (criterion 61).
    #[must_use]
    pub fn underlays(self) -> [bool; 3] {
        [
            self.on(Field::CentreWalk),
            self.on(Field::Contour),
            self.on(Field::ZigzagUnderlay),
        ]
    }

    /// Satin column: the numbers the port sews (criteria 57 to 61).
    #[must_use]
    pub fn satin_column(self) -> SatinColumnSettings {
        let [walk, contour, zigzag] = self.underlays();
        SatinColumnSettings {
            zigzag_spacing: self.zigzag_spacing(),
            pull_compensation: self.pull_compensation(),
            short_stitch_inset: f64::from(self.at(Field::ShortInset)) / 100.0,
            short_stitch_distance: self.hundredths(Field::ShortDistance),
            centre_walk: walk.then(|| CentreWalk {
                stitch_length: self.hundredths(Field::CentreWalkStitch),
                repeats: self.count(Field::CentreWalkRepeats, 2),
            }),
            contour: contour.then(|| ContourUnderlay {
                stitch_length: self.hundredths(Field::ContourStitch),
                inset: self.offset(Field::ContourInset),
            }),
            zigzag: zigzag.then(|| ZigzagUnderlay {
                spacing: self.hundredths(Field::ZigzagUnderlaySpacing),
                inset: self.zigzag_underlay_inset(),
            }),
        }
    }
}
