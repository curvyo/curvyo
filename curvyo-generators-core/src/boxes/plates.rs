//! The plates of a box, built from its finger pieces.

use crate::fingers::Split;
use crate::plate::{Corner, Edge, Fingers, Plate};

/// The dimensions every plate is built from.
#[derive(Debug, Clone)]
pub(crate) struct Sizes {
    pub(crate) width: f64,
    pub(crate) depth: f64,
    pub(crate) wall: f64,
    pub(crate) thickness: f64,
    pub(crate) clearance: f64,
    /// The pieces of the joint edges along the width, the depth and the height.
    pub(crate) finger: (Split, Split, Split),
}

impl Sizes {
    pub(crate) fn horizontal(&self) -> Plate {
        let (t, w, d) = (self.thickness, self.width, self.depth);
        let edge =
            |length: f64, split: &Split| Edge::Fingered(Fingers::new(t, length - t, split, true));
        Plate {
            width: w,
            height: d,
            corners: [Corner::Owned; 4],
            edges: [
                edge(w, &self.finger.0),
                edge(d, &self.finger.1),
                edge(w, &self.finger.0),
                edge(d, &self.finger.1),
            ],
            depths: [t; 4],
            clearance: self.clearance,
            hollow: None,
        }
    }

    /// A wall: `across` is its horizontal length, `along` the pieces of that direction,
    /// `side_even_solid` whether it owns the even pieces of its vertical edges, `capped` whether its top
    /// edge carries the lid's fingers.
    pub(crate) fn wall(
        &self,
        across: f64,
        along: &Split,
        side_even_solid: bool,
        capped: bool,
    ) -> Plate {
        let (t, h) = (self.thickness, self.wall);
        let top = if capped { t } else { 0.0 };
        let horizontal = Edge::Fingered(Fingers::new(t, across - t, along, false));
        let vertical = Edge::Fingered(Fingers::new(top, h - t, &self.finger.2, side_even_solid));
        let upper = if capped {
            Corner::Notched
        } else {
            Corner::Open
        };
        Plate {
            width: across,
            height: h,
            corners: [upper, upper, Corner::Notched, Corner::Notched],
            edges: [
                if capped {
                    horizontal.clone()
                } else {
                    Edge::Plain
                },
                vertical.clone(),
                horizontal,
                vertical,
            ],
            depths: [t; 4],
            clearance: self.clearance,
            hollow: None,
        }
    }
}

pub(crate) fn plain(width: f64, height: f64, depth: f64, clearance: f64) -> Plate {
    Plate {
        width,
        height,
        corners: [Corner::Open; 4],
        edges: [Edge::Plain, Edge::Plain, Edge::Plain, Edge::Plain],
        depths: [depth; 4],
        clearance,
        hollow: None,
    }
}
