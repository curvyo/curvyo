//! The nine anchors of a box: the four corners, the four edge midpoints and the centre. The typed
//! move of `specs/0047-transform-polish` and the laser's Start anchor of
//! `specs/0140-laser-positioning` share it (`adrs.md` P4); the type is named `BoxAnchor` because
//! `BoxPoint` is the gradient's.

use crate::Point;

/// One of the nine points of a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoxAnchor {
    /// The top left corner.
    TopLeft,
    /// The middle of the top edge.
    TopCentre,
    /// The top right corner.
    TopRight,
    /// The middle of the left edge.
    LeftMiddle,
    /// The centre; what plain Enter uses (criterion 38).
    #[default]
    Centre,
    /// The middle of the right edge.
    RightMiddle,
    /// The bottom left corner.
    BottomLeft,
    /// The middle of the bottom edge.
    BottomCentre,
    /// The bottom right corner.
    BottomRight,
}

impl BoxAnchor {
    /// The nine points row by row, top row first, left to right: the order of the radios of
    /// the Reference control and of their accessible names (criterion 41).
    pub const ALL: [Self; 9] = [
        Self::TopLeft,
        Self::TopCentre,
        Self::TopRight,
        Self::LeftMiddle,
        Self::Centre,
        Self::RightMiddle,
        Self::BottomLeft,
        Self::BottomCentre,
        Self::BottomRight,
    ];

    /// The position in [`BoxAnchor::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::TopLeft => 0,
            Self::TopCentre => 1,
            Self::TopRight => 2,
            Self::LeftMiddle => 3,
            Self::Centre => 4,
            Self::RightMiddle => 5,
            Self::BottomLeft => 6,
            Self::BottomCentre => 7,
            Self::BottomRight => 8,
        }
    }

    /// The point at `index` of [`BoxAnchor::ALL`], `None` beyond it.
    #[must_use]
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// Where this point lies on the box with corners `bounds` (`(min, max)`, document space,
    /// Y down).
    #[must_use]
    pub fn point(self, bounds: (Point, Point)) -> Point {
        let (min, max) = bounds;
        let column = self.index() % 3;
        let row = self.index() / 3;
        let pick = |low: f64, high: f64, step: usize| match step {
            0 => low,
            1 => f64::midpoint(low, high),
            _ => high,
        };
        Point::new(pick(min.x, max.x, column), pick(min.y, max.y, row))
    }

    /// Whether this is the centre (a cross mark; the others are squares).
    #[must_use]
    pub const fn is_centre(self) -> bool {
        matches!(self, Self::Centre)
    }

    /// The accessible name of its radio (criterion 41).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::TopCentre => "Top centre",
            Self::TopRight => "Top right",
            Self::LeftMiddle => "Left middle",
            Self::Centre => "Centre",
            Self::RightMiddle => "Right middle",
            Self::BottomLeft => "Bottom left",
            Self::BottomCentre => "Bottom centre",
            Self::BottomRight => "Bottom right",
        }
    }

    /// The first line of the hint chip of its mark (criterion 43).
    #[must_use]
    pub const fn hint_name(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left corner",
            Self::TopRight => "Top right corner",
            Self::BottomLeft => "Bottom left corner",
            Self::BottomRight => "Bottom right corner",
            Self::TopCentre => "Top centre",
            Self::LeftMiddle => "Left middle",
            Self::RightMiddle => "Right middle",
            Self::BottomCentre => "Bottom centre",
            Self::Centre => "Centre",
        }
    }

    /// The spelling a file stores for this anchor (`specs/0140-laser-positioning` `adrs.md` P4).
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::TopLeft => "top_left",
            Self::TopCentre => "top_centre",
            Self::TopRight => "top_right",
            Self::LeftMiddle => "left_middle",
            Self::Centre => "centre",
            Self::RightMiddle => "right_middle",
            Self::BottomLeft => "bottom_left",
            Self::BottomCentre => "bottom_centre",
            Self::BottomRight => "bottom_right",
        }
    }

    /// The anchor a stored spelling names.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|anchor| anchor.key() == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_anchor_round_trips_through_its_stored_spelling() {
        for anchor in BoxAnchor::ALL {
            assert_eq!(BoxAnchor::from_key(anchor.key()), Some(anchor));
        }
        assert_eq!(BoxAnchor::from_key("middle"), None);
    }
}
