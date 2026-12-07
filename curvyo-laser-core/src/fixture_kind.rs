//! The kinds of laser fixtures and the limits of their parameters (`specs/0102-laser-fixtures`
//! criteria 2, 15, 19, 20, 22, 23, 32 and 37; ADR 0049 §1 and §2; the pin of
//! `specs/0113-fixture-sets-and-pins` criteria 18 and 22, ADR 0059 §4).

use curvyo_document_core::Length;

/// The prefix of a fixture's stored kind (`curvyo.laser/<kind>`, ADR 0049 §1).
pub const KIND_PREFIX: &str = "curvyo.laser/";

/// A fixture kind this build knows, or [`FixtureKind::Unknown`] for any other stored kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureKind {
    /// The engraved bed grid with major lines and tapes.
    EngravedGrid,
    /// A board with slots.
    Holder,
    /// A keep-out rectangle, hatched.
    Clamp,
    /// An L-shaped fence.
    Stop,
    /// A round screw or bolt: a thread circle inside a head circle, on one centre.
    Screw,
    /// A round dowel pin of one diameter, single or gridded.
    Pin,
    /// A kind this build does not know: kept with its values, drawn never.
    Unknown,
}

impl FixtureKind {
    /// Reads a stored kind; every value that is not one of the six known kinds is unknown.
    #[must_use]
    pub fn from_stored(stored: &str) -> Self {
        match stored.strip_prefix(KIND_PREFIX) {
            Some("engraved_grid") => Self::EngravedGrid,
            Some("holder") => Self::Holder,
            Some("clamp") => Self::Clamp,
            Some("stop") => Self::Stop,
            Some("screw") => Self::Screw,
            Some("pin") => Self::Pin,
            _ => Self::Unknown,
        }
    }

    /// The stored kind text of a known kind; `None` for [`FixtureKind::Unknown`], whose stored
    /// text the document keeps as it was read.
    #[must_use]
    pub const fn stored(self) -> Option<&'static str> {
        match self {
            Self::EngravedGrid => Some("curvyo.laser/engraved_grid"),
            Self::Holder => Some("curvyo.laser/holder"),
            Self::Clamp => Some("curvyo.laser/clamp"),
            Self::Stop => Some("curvyo.laser/stop"),
            Self::Screw => Some("curvyo.laser/screw"),
            Self::Pin => Some("curvyo.laser/pin"),
            Self::Unknown => None,
        }
    }

    /// The word the maker reads for the kind: the tag of a selection and the row's word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::EngravedGrid => "Grid",
            Self::Holder => "Holder",
            Self::Clamp => "Clamp",
            Self::Stop => "Stop",
            Self::Screw => "Screw",
            Self::Pin => "Pin",
            Self::Unknown => "Unknown fixture",
        }
    }
}

/// The shape of a holder's slot (Frage 172 A: a rectangle or a circle).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotShape {
    /// A rectangle of a width and a height.
    Rectangle,
    /// A circle of a diameter.
    Circle,
}

/// The limits and the default of one length parameter, in millimetres (Proposal values of the
/// spec; a value outside the limits is set to the nearest one, never refused).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MmRange {
    /// The smallest allowed value.
    pub min: Length,
    /// The largest allowed value.
    pub max: Length,
    /// The value a new fixture or a damaged field reads as.
    pub default: Length,
}

impl MmRange {
    /// A range from its limits and its default, all in millimetres.
    #[must_use]
    pub fn new(min_mm: f64, max_mm: f64, default_mm: f64) -> Self {
        Self {
            min: Length::from_mm(min_mm),
            max: Length::from_mm(max_mm),
            default: Length::from_mm(default_mm),
        }
    }

    /// The value inside the range nearest to `value`, and whether it had to move. A value that is
    /// not finite reads as the default and counts as moved.
    #[must_use]
    pub fn clamp(self, value: Length) -> (Length, bool) {
        let mm = value.as_mm();
        if !mm.is_finite() {
            return (self.default, true);
        }
        if mm < self.min.as_mm() {
            (self.min, true)
        } else if mm > self.max.as_mm() {
            (self.max, true)
        } else {
            (value, false)
        }
    }
}

/// The spacing of the engraved grid: 1 to 100 mm, 10 by default (criterion 15).
#[must_use]
pub fn grid_spacing_range() -> MmRange {
    MmRange::new(1.0, 100.0, 10.0)
}

/// The grid's origin offset X or Y: a bed-sized offset, 0 by default (criterion 15).
#[must_use]
pub fn origin_offset_range() -> MmRange {
    MmRange::new(-10_000.0, 10_000.0, 0.0)
}

/// The grid's padding on one side as stored: 0 to 10,000 mm, 0 by default
/// (`specs/fr9h-bed-ruler-label-clipping` criterion 9). The field accepts at most half the bed's
/// extent on that axis ([`padding_limit`]); a stored value above that reads as that half.
#[must_use]
pub fn padding_range() -> MmRange {
    MmRange::new(0.0, 10_000.0, 0.0)
}

/// The most a grid's padding on one axis may be: half the bed's extent on that axis.
#[must_use]
pub fn padding_limit(extent_mm: f64) -> MmRange {
    MmRange::new(0.0, (extent_mm / 2.0).max(0.0), 0.0)
}

/// The number of lines between two major lines: 2 to 20, 5 by default (criterion 15).
pub const MAJOR_EVERY_RANGE: (u32, u32, u32) = (2, 20, 5);

/// A holder's width or height, a clamp's width or height: 1 to 1,000 mm, with the kind's default.
#[must_use]
pub fn board_side_range(default_mm: f64) -> MmRange {
    MmRange::new(1.0, 1000.0, default_mm)
}

/// A stop's leg: 1 to 1,000 mm, 60 mm by default (criterion 23).
#[must_use]
pub fn stop_leg_range() -> MmRange {
    MmRange::new(1.0, 1000.0, 60.0)
}

/// A stop's thickness: 0.5 to 50 mm, 5 mm by default (criterion 23).
#[must_use]
pub fn stop_thickness_range() -> MmRange {
    MmRange::new(0.5, 50.0, 5.0)
}

/// Which of a stop's three sizes was typed or dragged: the one that gives way (D24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopPart {
    /// Leg 1, along the stop's width.
    LegA,
    /// Leg 2, along the stop's height.
    LegB,
    /// The thickness of both legs.
    Thickness,
}

/// A stop's legs and thickness `[leg 1, leg 2, thickness]` with `value` set for `part` and the
/// others kept: a leg is never shorter than the thickness, the thickness never above the shorter
/// leg or 50 mm (criterion 23, D24). Returns the three sizes and whether `value` had to move.
#[must_use]
pub fn stop_legs(part: StopPart, value: Length, sizes: [Length; 3]) -> ([Length; 3], bool) {
    let [leg_a, leg_b, thickness] = sizes;
    match part {
        StopPart::LegA | StopPart::LegB => {
            let (leg, mut moved) = stop_leg_range().clamp(value);
            let leg = if leg.as_mm() < thickness.as_mm() {
                moved = true;
                thickness
            } else {
                leg
            };
            if part == StopPart::LegA {
                ([leg, leg_b, thickness], moved)
            } else {
                ([leg_a, leg, thickness], moved)
            }
        }
        StopPart::Thickness => {
            let (t, mut moved) = stop_thickness_range().clamp(value);
            let shorter = leg_a.as_mm().min(leg_b.as_mm());
            let t = if t.as_mm() > shorter {
                moved = true;
                Length::from_mm(shorter)
            } else {
                t
            };
            ([leg_a, leg_b, t], moved)
        }
    }
}

/// A screw's thread diameter: 0.5 to 1,000 mm, 6 mm by default (criterion 37, an M6 screw). The
/// thread is never larger than the head (see [`screw_diameters`]).
#[must_use]
pub fn screw_thread_range() -> MmRange {
    MmRange::new(0.5, 1000.0, 6.0)
}

/// A screw's head diameter: 0.5 to 1,000 mm, 10 mm by default (criterion 37).
#[must_use]
pub fn screw_head_range() -> MmRange {
    MmRange::new(0.5, 1000.0, 10.0)
}

/// Which of a screw's two diameters was typed or dragged: the one that gives way (D24, D26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrewPart {
    /// The thread circle.
    Thread,
    /// The head circle.
    Head,
}

/// A screw's diameters with `value` set for `part` and the other one kept: `value` is clamped to
/// its range and then to the other circle (the thread never above the head). Returns the thread,
/// the head and whether `value` had to move.
#[must_use]
pub fn screw_diameters(
    part: ScrewPart,
    value: Length,
    thread: Length,
    head: Length,
) -> (Length, Length, bool) {
    match part {
        ScrewPart::Thread => {
            let (value, moved) = screw_thread_range().clamp(value);
            if value.as_mm() > head.as_mm() {
                (head, head, true)
            } else {
                (value, head, moved)
            }
        }
        ScrewPart::Head => {
            let (value, moved) = screw_head_range().clamp(value);
            if value.as_mm() < thread.as_mm() {
                (thread, thread, true)
            } else {
                (thread, value, moved)
            }
        }
    }
}

/// A pin's diameter: 0.5 to 1,000 mm, 6 mm by default (`0113` criterion 18, Proposal).
#[must_use]
pub fn pin_diameter_range() -> MmRange {
    MmRange::new(0.5, 1000.0, 6.0)
}

/// A slot's width, height or diameter: 0.5 to 1,000 mm, 20 mm by default (criteria 19 and 20).
#[must_use]
pub fn slot_size_range() -> MmRange {
    MmRange::new(0.5, 1000.0, 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_five_stored_kinds_read_and_anything_else_is_unknown() {
        assert_eq!(
            FixtureKind::from_stored("curvyo.laser/screw"),
            FixtureKind::Screw
        );
        assert_eq!(
            FixtureKind::from_stored("curvyo.laser/engraved_grid"),
            FixtureKind::EngravedGrid
        );
        assert_eq!(
            FixtureKind::from_stored("curvyo.laser/holder"),
            FixtureKind::Holder
        );
        assert_eq!(
            FixtureKind::from_stored("curvyo.laser/clamp"),
            FixtureKind::Clamp
        );
        assert_eq!(
            FixtureKind::from_stored("curvyo.laser/stop"),
            FixtureKind::Stop
        );
        assert_eq!(
            FixtureKind::from_stored("curvyo.laser/turntable"),
            FixtureKind::Unknown
        );
        assert_eq!(FixtureKind::from_stored("holder"), FixtureKind::Unknown);
    }

    #[test]
    fn a_pin_is_a_known_kind_with_its_diameter_range() {
        assert_eq!(
            FixtureKind::from_stored("curvyo.laser/pin"),
            FixtureKind::Pin
        );
        assert_eq!(FixtureKind::Pin.stored(), Some("curvyo.laser/pin"));
        assert_eq!(FixtureKind::Pin.word(), "Pin");
        let range = pin_diameter_range();
        assert_eq!(
            (range.min, range.max, range.default),
            (
                Length::from_mm(0.5),
                Length::from_mm(1000.0),
                Length::from_mm(6.0)
            )
        );
        assert_eq!(
            range.clamp(Length::from_mm(2000.0)),
            (Length::from_mm(1000.0), true)
        );
        assert_eq!(
            FixtureKind::from_stored("curvyo.laser/pins"),
            FixtureKind::Unknown,
            "an unknown kind stays unknown"
        );
    }

    #[test]
    fn a_known_kind_stores_its_text_and_an_unknown_one_has_none() {
        assert_eq!(
            FixtureKind::Stop.stored(),
            Some("curvyo.laser/stop"),
            "round trip of a known kind"
        );
        assert_eq!(FixtureKind::Unknown.stored(), None);
        assert_eq!(FixtureKind::Unknown.word(), "Unknown fixture");
        assert_eq!(FixtureKind::Clamp.word(), "Clamp");
    }

    #[test]
    fn a_value_outside_its_range_moves_to_the_nearest_limit_and_is_reported() {
        let spacing = grid_spacing_range();
        assert_eq!(
            spacing.clamp(Length::from_mm(0.5)),
            (Length::from_mm(1.0), true)
        );
        assert_eq!(
            spacing.clamp(Length::from_mm(250.0)),
            (Length::from_mm(100.0), true)
        );
        assert_eq!(
            spacing.clamp(Length::from_mm(10.0)),
            (Length::from_mm(10.0), false)
        );
    }

    #[test]
    fn a_value_that_is_not_finite_reads_as_the_default() {
        assert_eq!(
            board_side_range(60.0).clamp(Length::from_mm(f64::NAN)),
            (Length::from_mm(60.0), true)
        );
    }

    #[test]
    fn the_defaults_of_criterion_two_and_nineteen_are_the_proposal_sizes() {
        assert_eq!(board_side_range(100.0).default, Length::from_mm(100.0));
        assert_eq!(board_side_range(40.0).default, Length::from_mm(40.0));
        assert_eq!(slot_size_range().default, Length::from_mm(20.0));
        assert_eq!(stop_thickness_range().default, Length::from_mm(5.0));
        assert_eq!(MAJOR_EVERY_RANGE.2, 5);
        assert_eq!(screw_thread_range().default, Length::from_mm(6.0));
        assert_eq!(screw_head_range().default, Length::from_mm(10.0));
        assert_eq!(screw_head_range().min, Length::from_mm(0.5));
        assert_eq!(screw_thread_range().max, Length::from_mm(1000.0));
    }

    #[test]
    fn a_stop_leg_never_falls_below_its_thickness_nor_the_thickness_above_the_shorter_leg() {
        let mm = Length::from_mm;
        let sizes = [mm(60.0), mm(20.0), mm(5.0)];
        assert_eq!(
            stop_legs(StopPart::LegA, mm(3.0), sizes),
            ([mm(5.0), mm(20.0), mm(5.0)], true)
        );
        assert_eq!(
            stop_legs(StopPart::Thickness, mm(30.0), sizes),
            ([mm(60.0), mm(20.0), mm(20.0)], true)
        );
        assert_eq!(
            stop_legs(StopPart::Thickness, mm(80.0), [mm(60.0), mm(60.0), mm(5.0)]),
            ([mm(60.0), mm(60.0), mm(50.0)], true)
        );
        assert_eq!(
            stop_legs(StopPart::LegB, mm(40.0), sizes),
            ([mm(60.0), mm(40.0), mm(5.0)], false)
        );
    }

    #[test]
    fn a_screw_thread_never_passes_its_head_and_the_typed_value_gives_way() {
        let mm = Length::from_mm;
        assert_eq!(
            screw_diameters(ScrewPart::Thread, mm(12.0), mm(6.0), mm(10.0)),
            (mm(10.0), mm(10.0), true)
        );
        assert_eq!(
            screw_diameters(ScrewPart::Head, mm(4.0), mm(6.0), mm(10.0)),
            (mm(6.0), mm(6.0), true)
        );
        assert_eq!(
            screw_diameters(ScrewPart::Head, mm(14.0), mm(6.0), mm(10.0)),
            (mm(6.0), mm(14.0), false)
        );
        assert_eq!(
            screw_diameters(ScrewPart::Thread, mm(0.1), mm(6.0), mm(10.0)),
            (mm(0.5), mm(10.0), true)
        );
        assert_eq!(FixtureKind::Screw.word(), "Screw");
        assert_eq!(FixtureKind::Screw.stored(), Some("curvyo.laser/screw"));
    }
}
