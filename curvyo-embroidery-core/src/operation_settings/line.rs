//! The line stitches' fields (`specs/0160-embroidery` criteria 6, 35 to 37, 47, 48): their spec
//! rows and the numbers Running, Bean, Zigzag, E-stitch and Ripple read.

use curvyo_inkstitch_core::Mm;

use super::{EmbroiderySettings, Field, Row};

/// Which side of its line an E-stitch's arms go (criterion 47).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StitchSide {
    /// Inside a closed line, left of an open one's drawn direction.
    Inside,
    /// The other side.
    Outside,
}

/// Which way a Ripple's copies step (criterion 48).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RippleDirection {
    /// Into a closed line, left of an open one's drawn direction.
    Inward,
    /// The other way.
    Outward,
}

/// Where a Lettering trims inside a text (criterion 188, `adrs.md` EM73).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LetteringTrim {
    /// Jumps inside a word, a trim at each word gap.
    BetweenWords,
    /// A trim at every join between letters.
    BetweenLetters,
    /// Jumps only.
    Never,
}

/// The stored choices of a pick, in raw order (the first is the default).
pub(super) const SIDES: [&str; 2] = ["inside", "outside"];
pub(super) const DIRECTIONS: [&str; 2] = ["inward", "outward"];
pub(super) const TRIMS: [&str; 3] = ["between_words", "between_letters", "never"];

/// The spec row of a line stitch field: key, scale, step, min, max, default and message; lengths
/// are raw hundredths of a mm, repeats and lines a count.
pub(super) const fn row(field: Field) -> Row {
    match field {
        Field::StitchLength => (
            "stitch_length_mm",
            100.0,
            10,
            100,
            1_000,
            250,
            "Stitch length is 1.0 to 10.0 mm.",
        ),
        Field::Repeats => ("repeats", 1.0, 2, 1, 5, 1, "Repeats is 1, 3 or 5."),
        Field::BeanRepeats => ("repeats", 1.0, 1, 1, 3, 1, "Repeats is 1 to 3."),
        Field::Width => (
            "width_mm",
            100.0,
            10,
            30,
            1_000,
            200,
            "Width is 0.3 to 10.0 mm.",
        ),
        Field::Spacing => (
            "spacing_mm",
            100.0,
            10,
            40,
            1_000,
            200,
            "Spacing is 0.4 to 10.0 mm.",
        ),
        Field::EStitchSpacing => (
            "spacing_mm",
            100.0,
            10,
            50,
            2_000,
            250,
            "Spacing is 0.5 to 20.0 mm.",
        ),
        Field::EStitchWidth => (
            "width_mm",
            100.0,
            10,
            50,
            1_000,
            200,
            "Width is 0.5 to 10.0 mm.",
        ),
        Field::Side => ("side", 1.0, 1, 0, 1, 0, "Side is Inside or Outside."),
        Field::LetteringTrim => (
            "trim",
            1.0,
            1,
            0,
            2,
            0,
            "Trim is Between words, Between letters or Never.",
        ),
        Field::Lines => ("lines", 1.0, 1, 2, 50, 5, "Lines is 2 to 50."),
        Field::RippleSpacing => (
            "spacing_mm",
            100.0,
            10,
            30,
            2_000,
            200,
            "Spacing is 0.3 to 20.0 mm.",
        ),
        // Direction; the other families' fields have their rows in `fill` and `satin`.
        _ => (
            "direction",
            1.0,
            1,
            0,
            1,
            0,
            "Direction is Inward or Outward.",
        ),
    }
}

impl EmbroiderySettings {
    /// Running stitch: the stitch length.
    #[must_use]
    pub fn stitch_length(self) -> Mm {
        self.hundredths(Field::StitchLength)
    }

    /// Running stitch: how often each line runs (1, 3 or 5).
    #[must_use]
    pub fn repeats(self) -> u8 {
        self.count(Field::Repeats, 1)
    }

    /// Bean: how often each stitch is sewn back and forward again (1 to 3).
    #[must_use]
    pub fn bean_repeats(self) -> u8 {
        self.count(Field::BeanRepeats, 1)
    }

    /// Zigzag: the width across the line.
    #[must_use]
    pub fn width(self) -> Mm {
        self.hundredths(Field::Width)
    }

    /// Zigzag: the spacing from peak to peak.
    #[must_use]
    pub fn spacing(self) -> Mm {
        self.hundredths(Field::Spacing)
    }

    /// E-stitch: the spacing between base points.
    #[must_use]
    pub fn e_stitch_spacing(self) -> Mm {
        self.hundredths(Field::EStitchSpacing)
    }

    /// E-stitch: the length of an arm.
    #[must_use]
    pub fn e_stitch_width(self) -> Mm {
        self.hundredths(Field::EStitchWidth)
    }

    /// E-stitch: the side of the arms.
    #[must_use]
    pub fn side(self) -> StitchSide {
        if self.at(Field::Side) == 0 {
            StitchSide::Inside
        } else {
            StitchSide::Outside
        }
    }

    /// Ripple: how many copies, the line itself included (2 to 50).
    #[must_use]
    pub fn lines(self) -> u8 {
        self.count(Field::Lines, 5)
    }

    /// Ripple: the spacing between copies.
    #[must_use]
    pub fn ripple_spacing(self) -> Mm {
        self.hundredths(Field::RippleSpacing)
    }

    /// Lettering: where a text trims between its letters.
    #[must_use]
    pub fn lettering_trim(self) -> LetteringTrim {
        match self.at(Field::LetteringTrim) {
            1 => LetteringTrim::BetweenLetters,
            2 => LetteringTrim::Never,
            _ => LetteringTrim::BetweenWords,
        }
    }

    /// Ripple: the way the copies step.
    #[must_use]
    pub fn direction(self) -> RippleDirection {
        if self.at(Field::Direction) == 0 {
            RippleDirection::Inward
        } else {
            RippleDirection::Outward
        }
    }
}
