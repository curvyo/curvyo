//! The embroidery operation kinds with their names and fields, and the thread colour
//! (`specs/0160-embroidery` criteria 5, 34, 46, 55, 69, 187, `adrs.md` EM5, EM14, EM19, EM20, EM73).

use crate::operation_settings::Field;

/// The `op_settings` key of the thread colour (Proposal: no colour register exists on an
/// operation node, so the colour rides with the numbers).
pub const KEY_THREAD: &str = "thread_colour";

/// What an operation of an embroidery page does (Frage 428).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OpKind {
    /// Single stitches of a set length along each line.
    Running,
    /// Each closed area filled with staggered rows.
    Tatami,
    /// A zigzag column along each line, as wide as its stroke.
    Satin,
    /// A running stitch whose every stitch is sewn forward, back and forward (criterion 35).
    Bean,
    /// The needle down at each node of the line, nothing added (criterion 36).
    Manual,
    /// An open zigzag of set width and spacing along each line (criterion 37).
    Zigzag,
    /// A running stitch with an arm out to one side at each interval (criterion 47).
    EStitch,
    /// Copies of each line stepped inward or outward, as one running stitch (criterion 48).
    Ripple,
    /// A covering zigzag between two rails, its width following them (criterion 55).
    SatinColumn,
    /// Each closed area filled with rings that follow its outline inward (criterion 70).
    Contour,
    /// Each closed area filled with rows that follow a guide line (criterion 82).
    Guided,
    /// Each closed area sewn as one running line along a tile pattern (criterion 83).
    Meander,
    /// Each closed area filled with circles around a centre (criterion 84).
    Circular,
    /// A tatami sewing a share of its rows that runs from one side to the other (criterion 85).
    Gradient,
    /// A motif repeated along each line as running stitch (criterion 147).
    PatternStitch,
    /// Each closed area sewn as crosses on a square grid (criterion 150).
    CrossStitch,
    /// Each closed area sewn as a tartan of a sett of coloured stripes (criterion 151).
    Tartan,
    /// Texts sewn letter by letter: a stitch font as digitised, an outline font as fill and
    /// satin, a single-line font as running stitch (criteria 187, 188, `adrs.md` EM73).
    Lettering,
}

impl OpKind {
    /// Every kind, in Select-bar order (criteria 55, 69, `ux-notes.md` 20.2): the bar's first row,
    /// then its second.
    pub const ALL: [Self; 18] = [
        Self::Running,
        Self::Bean,
        Self::Tatami,
        Self::Contour,
        Self::Satin,
        Self::SatinColumn,
        Self::Manual,
        Self::Zigzag,
        Self::EStitch,
        Self::Ripple,
        Self::PatternStitch,
        Self::Guided,
        Self::Meander,
        Self::Circular,
        Self::Gradient,
        Self::CrossStitch,
        Self::Tartan,
        Self::Lettering,
    ];

    /// Whether the kind takes closed areas (criterion 108), else a line kind (criterion 106).
    #[must_use]
    pub const fn is_fill(self) -> bool {
        self.takes_fill_pattern() || matches!(self, Self::CrossStitch | Self::Tartan)
    }

    /// Whether the kind is one of the six fills with a Pattern group (criterion 149): not Cross
    /// stitch or Tartan, whose areas are sewn as crosses and stripes.
    #[must_use]
    pub const fn takes_fill_pattern(self) -> bool {
        matches!(
            self,
            Self::Tatami
                | Self::Contour
                | Self::Guided
                | Self::Meander
                | Self::Circular
                | Self::Gradient
        )
    }

    /// Whether the kind ends where its strategy ends, so a fill End marker does not apply
    /// (criterion 108: Contour and Circular take Start only; Cross stitch ends where its cycle
    /// began and Tartan where its last stripe ends, Proposal).
    #[must_use]
    pub const fn takes_end(self) -> bool {
        self.is_fill()
            && !matches!(
                self,
                Self::Contour | Self::Circular | Self::CrossStitch | Self::Tartan
            )
    }

    /// Whether the kind's button sits in the Select bar's second row, the rarer kinds
    /// (criterion 55, `ux-notes.md` 20.2).
    #[must_use]
    pub const fn second_row(self) -> bool {
        matches!(
            self,
            Self::Manual
                | Self::Zigzag
                | Self::EStitch
                | Self::Ripple
                | Self::PatternStitch
                | Self::Guided
                | Self::Meander
                | Self::Circular
                | Self::Gradient
                | Self::CrossStitch
                | Self::Tartan
                | Self::Lettering
        )
    }

    /// The stored `op_kind`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Tatami => "tatami",
            Self::Satin => "satin",
            Self::Bean => "bean",
            Self::Manual => "manual",
            Self::Zigzag => "zigzag",
            Self::EStitch => "e_stitch",
            Self::Ripple => "ripple",
            Self::SatinColumn => "satin_column",
            Self::Contour => "contour",
            Self::Guided => "guided",
            Self::Meander => "meander",
            Self::Circular => "circular",
            Self::Gradient => "gradient",
            Self::PatternStitch => "pattern_stitch",
            Self::CrossStitch => "cross_stitch",
            Self::Tartan => "tartan",
            Self::Lettering => "lettering",
        }
    }

    /// The kind a stored `op_kind` names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    /// The name and the start of a new operation's name ("Running stitch 1").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Running => "Running stitch",
            Self::Tatami => "Tatami fill",
            Self::Satin => "Satin",
            Self::Bean => "Bean",
            Self::Manual => "Manual",
            Self::Zigzag => "Zigzag",
            Self::EStitch => "E-stitch",
            Self::Ripple => "Ripple",
            Self::SatinColumn => "Satin column",
            Self::Contour => "Contour",
            Self::Guided => "Guided",
            Self::Meander => "Meander",
            Self::Circular => "Circular",
            Self::Gradient => "Gradient",
            Self::PatternStitch => "Pattern stitch",
            Self::CrossStitch => "Cross stitch",
            Self::Tartan => "Tartan",
            Self::Lettering => "Lettering",
        }
    }

    /// The fields of the kind, in panel order.
    #[must_use]
    pub const fn fields(self) -> &'static [Field] {
        match self {
            Self::Running => &[Field::StitchLength, Field::Repeats],
            Self::Tatami => &[
                Field::Angle,
                Field::RowSpacing,
                Field::MaxStitch,
                Field::Staggers,
                Field::Expand,
                Field::EndRowSpacing,
                Field::Underlay,
                Field::UnderlayAngle,
                Field::UnderlaySpacing,
                Field::UnderlayInset,
                Field::UnderlayMaxStitch,
            ],
            Self::Guided => &[
                Field::GuidedStrategy,
                Field::RowSpacing,
                Field::MaxStitch,
                Field::Staggers,
                Field::Underlay,
                Field::UnderlayAngle,
                Field::UnderlaySpacing,
                Field::UnderlayInset,
                Field::UnderlayMaxStitch,
            ],
            Self::Meander => &[
                Field::Pattern,
                Field::Scale,
                Field::Angle,
                Field::StitchLength,
                Field::Expand,
                Field::Seed,
                Field::Underlay,
                Field::UnderlayAngle,
                Field::UnderlaySpacing,
                Field::UnderlayInset,
                Field::UnderlayMaxStitch,
            ],
            Self::Circular => &[
                Field::RowSpacing,
                Field::StitchLength,
                Field::Expand,
                Field::EndRowSpacing,
                Field::Underlay,
                Field::UnderlayAngle,
                Field::UnderlaySpacing,
                Field::UnderlayInset,
                Field::UnderlayMaxStitch,
            ],
            Self::Gradient => &[
                Field::Angle,
                Field::RowSpacing,
                Field::MaxStitch,
                Field::Staggers,
                Field::From,
                Field::To,
            ],
            Self::Contour => &[
                Field::RowSpacing,
                Field::StitchLength,
                Field::ContourStrategy,
                Field::Join,
                Field::Clockwise,
                Field::Expand,
                Field::Underlay,
                Field::UnderlayAngle,
                Field::UnderlaySpacing,
                Field::UnderlayInset,
                Field::UnderlayMaxStitch,
            ],
            Self::Satin => &[Field::ZigzagSpacing],
            Self::Bean => &[Field::StitchLength, Field::BeanRepeats],
            Self::Zigzag => &[Field::Width, Field::Spacing],
            Self::EStitch => &[Field::EStitchSpacing, Field::EStitchWidth, Field::Side],
            Self::Ripple => &[
                Field::Lines,
                Field::RippleSpacing,
                Field::Direction,
                Field::StitchLength,
            ],
            Self::SatinColumn => &[
                Field::ZigzagSpacing,
                Field::PullCompensation,
                Field::MaxWidth,
                Field::ShortInset,
                Field::ShortDistance,
                Field::CentreWalk,
                Field::CentreWalkStitch,
                Field::CentreWalkRepeats,
                Field::Contour,
                Field::ContourStitch,
                Field::ContourInset,
                Field::ZigzagUnderlay,
                Field::ZigzagUnderlaySpacing,
                Field::ZigzagUnderlayInset,
            ],
            // Manual has none; Pattern stitch, Cross stitch, Tartan and Lettering their own.
            _ => self.pattern_fields(),
        }
    }
}

impl OpKind {
    /// The fields of the pattern kinds and Lettering, in panel order (criteria 147, 150, 151,
    /// 188).
    const fn pattern_fields(self) -> &'static [Field] {
        match self {
            Self::PatternStitch => &[Field::RepeatLength, Field::WidthPct, Field::StitchLength],
            Self::CrossStitch => &[
                Field::Cell,
                Field::CrossAngle,
                Field::Coverage,
                Field::CrossMethod,
                Field::CrossRepeats,
            ],
            Self::Tartan => &[
                Field::Symmetric,
                Field::Angle,
                Field::TartanRowSpacing,
                Field::TartanStitchLength,
            ],
            Self::Lettering => &[Field::LetteringTrim],
            _ => &[],
        }
    }
}

/// A thread colour as 0xRRGGBB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ThreadColour(u32);

impl ThreadColour {
    /// The colour of `r`, `g`, `b`.
    #[must_use]
    pub fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
    }

    /// The colour a "#RRGGBB" text names.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        (hex.len() == 6)
            .then(|| u32::from_str_radix(hex, 16).ok())
            .flatten()
            .map(Self)
    }

    /// "#RRGGBB".
    #[must_use]
    pub fn hex(self) -> String {
        format!("#{:06X}", self.0)
    }

    /// The red, green and blue bytes.
    #[must_use]
    pub fn channels(self) -> (u8, u8, u8) {
        let byte = |shift: u32| u8::try_from((self.0 >> shift) & 0xFF).unwrap_or(u8::MAX);
        (byte(16), byte(8), byte(0))
    }
}
