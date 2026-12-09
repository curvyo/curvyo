//! The kinds of a CNC operation (`specs/0161-cnc-output` criteria 5, 33, 34, `adrs.md` CN2, CN14):
//! Profile with its Side, Pocket, Drill, V-carve (criterion 52) and Face, Bore, Chamfer and
//! Dogbone slot (`specs/bn46-cnc-flat-and-round-operations`), and the milling Direction;
//! their numbers live in `operation_options`.

use crate::entry::Entry;
use crate::tools::ToolKind;

/// The stored kind of a Profile operation.
pub const PROFILE_KIND: &str = "profile";

/// What a CNC operation does (criterion 33, Frage 496 A).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OpKind {
    /// The tool along the outline, on the Side's side of it.
    #[default]
    Profile,
    /// All material inside a closed outline, in offset rings from the outside in.
    Pocket,
    /// A plunge at the centre of each item, in pecks.
    Drill,
    /// A V-bit along the medial axis of a closed area, deeper where it is wider (criterion 52).
    VCarve,
    /// The top of the workpiece taken down flat inside shapes or the work area (`bn46`).
    Face,
    /// A round hole larger than the tool, circled in rings and turns down (`bn46`).
    Bore,
    /// A V-bit's slanted edge of a chosen width along an outline (`bn46`).
    Chamfer,
    /// A rectangular slot with relief cut into each inside corner (`bn46`).
    Dogbone,
}

impl OpKind {
    /// Every kind, in the Select bar's order.
    pub const ALL: [Self; 8] = [
        Self::Profile,
        Self::Pocket,
        Self::Drill,
        Self::VCarve,
        Self::Face,
        Self::Bore,
        Self::Chamfer,
        Self::Dogbone,
    ];

    /// The kinds behind the Select bar's ">>" expander.
    #[must_use]
    pub const fn second_row(self) -> bool {
        matches!(
            self,
            Self::Face | Self::Bore | Self::Chamfer | Self::Dogbone
        )
    }

    /// The entries the kind offers, the ramped one first (`adrs.md` FR6); none for a kind that
    /// has no Entry field.
    #[must_use]
    pub const fn entries(self) -> &'static [Entry] {
        match self {
            Self::Face | Self::Dogbone => &[Entry::Ramp, Entry::Plunge],
            Self::Bore => &[Entry::Helix, Entry::Plunge],
            _ => &[],
        }
    }

    /// A new operation's step-over in % of the diameter (criterion 2).
    #[must_use]
    pub const fn step_over_default(self) -> f64 {
        match self {
            Self::Face => 50.0,
            _ => 40.0,
        }
    }

    /// The stored `op_kind`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Profile => PROFILE_KIND,
            Self::Pocket => "pocket",
            Self::Drill => "drill",
            Self::VCarve => "vcarve",
            Self::Face => "face",
            Self::Bore => "bore",
            Self::Chamfer => "chamfer",
            Self::Dogbone => "dogbone",
        }
    }

    /// The word ("Pocket"), which also names a new operation ("Pocket 1").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Profile => "Profile",
            Self::Pocket => "Pocket",
            Self::Drill => "Drill",
            Self::VCarve => "V-carve",
            Self::Face => "Face",
            Self::Bore => "Bore",
            Self::Chamfer => "Chamfer",
            Self::Dogbone => "Dogbone slot",
        }
    }

    /// The kind a stored `op_kind` names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// Whether the kind takes a tool of `tool` (criteria 35, 48): Profile flat and ball end
    /// mills and a V-bit (On the line only, [`OpKind::takes_on`]), Pocket flat and ball end
    /// mills, Drill a drill or a flat end mill, V-carve V-bits only.
    #[must_use]
    pub const fn takes(self, tool: ToolKind) -> bool {
        matches!(
            (self, tool),
            (
                Self::Profile,
                ToolKind::Flat | ToolKind::Ball | ToolKind::VBit
            ) | (Self::Pocket | Self::Bore, ToolKind::Flat | ToolKind::Ball)
                | (Self::Drill, ToolKind::Flat | ToolKind::Drill)
                | (Self::VCarve | Self::Chamfer, ToolKind::VBit)
                | (Self::Face | Self::Dogbone, ToolKind::Flat)
        )
    }

    /// Whether the kind on `side` takes a tool of `tool`: a Profile takes a V-bit On the line
    /// only (criterion 48).
    #[must_use]
    pub const fn takes_on(self, side: Side, tool: ToolKind) -> bool {
        self.takes(tool)
            && !(matches!(self, Self::Profile)
                && matches!(tool, ToolKind::VBit)
                && !matches!(side, Side::OnLine))
    }
}

/// Which side of the outline the tool centre runs (criterion 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Side {
    /// Outside by the tool radius: the part keeps its size.
    #[default]
    Outside,
    /// Inside by the tool radius: a hole keeps its size.
    Inside,
    /// On the outline itself, half the tool each side; open paths too (criterion 34).
    OnLine,
}

impl Side {
    /// Every side, in the Select bar's and the Side strip's order.
    pub const ALL: [Self; 3] = [Self::Outside, Self::Inside, Self::OnLine];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Outside => "outside",
            Self::Inside => "inside",
            Self::OnLine => "on_line",
        }
    }

    /// The word ("Outside").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Outside => "Outside",
            Self::Inside => "Inside",
            Self::OnLine => "On the line",
        }
    }

    /// The side a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// The milling direction with the spindle clockwise (criterion 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Direction {
    /// Conventional (up) milling: the default (Proposal).
    #[default]
    Conventional,
    /// Climb (down) milling: the finished wall on the tool's right.
    Climb,
}

impl Direction {
    /// Both directions.
    pub const ALL: [Self; 2] = [Self::Conventional, Self::Climb];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Conventional => "conventional",
            Self::Climb => "climb",
        }
    }

    /// The word ("Conventional").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Conventional => "Conventional",
            Self::Climb => "Climb",
        }
    }

    /// The direction a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.key() == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c35_each_kind_takes_its_tools() {
        assert!(OpKind::Pocket.takes(ToolKind::Flat) && !OpKind::Pocket.takes(ToolKind::Drill));
        assert!(OpKind::Drill.takes(ToolKind::Drill) && OpKind::Drill.takes(ToolKind::Flat));
        assert!(!OpKind::Profile.takes(ToolKind::Drill));
        assert_eq!(OpKind::parse("drill"), Some(OpKind::Drill));
        assert_eq!(Side::parse("on_line"), Some(Side::OnLine));
    }
}
