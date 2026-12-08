//! The kinds of a CNC tool and the form of its flutes (`specs/0161-cnc-output` criteria 35, 48,
//! `specs/hhhm-cnc-materials` criterion 7): plain data, no numbers.

/// What a tool is (criterion 35): set when it is added, not changed later (Proposal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ToolKind {
    /// A flat end mill: every slice 1 tool, and a stored tool without a kind.
    #[default]
    Flat,
    /// A drill: diameter, flutes, plunge feed and spindle speed; no feed or step-down.
    Drill,
    /// A ball end mill: as a flat end mill (criterion 48).
    Ball,
    /// A V-bit: an angle and a tip besides a flat end mill's numbers (criterion 48).
    VBit,
}

impl ToolKind {
    /// Every kind, in the Tools tab's add bar order.
    pub const ALL: [Self; 4] = [Self::Flat, Self::Ball, Self::VBit, Self::Drill];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Drill => "drill",
            Self::Ball => "ball",
            Self::VBit => "v_bit",
        }
    }

    /// The word that starts a tool's name ("Flat", "Drill", "Ball", "V").
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Flat => "Flat",
            Self::Drill => "Drill",
            Self::Ball => "Ball",
            Self::VBit => "V",
        }
    }

    /// The kind a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// How a cutter's flutes run (`specs/hhhm-cnc-materials` criterion 7): nothing is calculated from
/// it, it is known and warned about (criterion 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FluteForm {
    /// Straight flutes: neither lift nor press the chips.
    #[default]
    Straight,
    /// Spiral upcut: lifts the chips out of the cut.
    SpiralUp,
    /// Spiral downcut: presses the chips down.
    SpiralDown,
}

impl FluteForm {
    /// Every form, in the strip's order.
    pub const ALL: [Self; 3] = [Self::Straight, Self::SpiralUp, Self::SpiralDown];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Straight => "straight",
            Self::SpiralUp => "upcut",
            Self::SpiralDown => "downcut",
        }
    }

    /// The form a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.key() == key)
    }
}
