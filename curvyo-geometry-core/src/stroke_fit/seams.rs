//! Where a live stroke is cut into chunks: the seam tips and their tangents.

use kurbo::{Point, Vec2};

use super::COINCIDENT_MM;
use super::runs::{corner_reach, corners};

/// The arc length between two seams, in millimetres (Proposal).
pub const SEAM_SPACING_MM: f64 = 6.0;
/// How far before and after a seam its tangent chord reaches, in millimetres.
const SEAM_TANGENT_MM: f64 = 1.0;
/// A corner this close to a seam (mm of arc) takes its place.
pub(super) const CORNER_SNAP_MM: f64 = 1.0;
/// The least run past a seam before it is final, in millimetres.
pub(super) const FINAL_FLOOR_MM: f64 = 1.0;

/// A seam: the tip it sits on and its tangent, `None` at a corner or a free end.
#[derive(Debug, Clone, Copy)]
pub(super) struct Seam {
    pub(super) index: usize,
    pub(super) tangent: Option<Vec2>,
}

/// The seam for the candidate tip `j` of the tips `tips` (arc lengths `arc`, within `accuracy`):
/// a corner within 1 mm of arc takes its place, else `j` with the chord of the tips 1 mm before
/// and after it as its tangent. `last` is the index of the previous seam.
pub(super) fn seam_at(tips: &[Point], arc: &[f64], accuracy: f64, j: usize, last: usize) -> Seam {
    let end = tips.len() - 1;
    let reach = corner_reach(accuracy);
    let mut low = j;
    while low > last && arc[low] > arc[j] - CORNER_SNAP_MM - reach {
        low -= 1;
    }
    let corner = corners(&tips[low..=end], accuracy)
        .into_iter()
        .map(|c| c + low)
        .filter(|&c| c > last && c < end)
        .filter(|&c| (arc[c] - arc[j]).abs() <= CORNER_SNAP_MM)
        .min_by(|&a, &b| {
            let (da, db) = ((arc[a] - arc[j]).abs(), (arc[b] - arc[j]).abs());
            da.total_cmp(&db).then(a.cmp(&b))
        });
    if let Some(index) = corner {
        return Seam {
            index,
            tangent: None,
        };
    }
    let mut before = j;
    while before > 0 && arc[before] > arc[j] - SEAM_TANGENT_MM {
        before -= 1;
    }
    let mut after = j;
    while after < end && arc[after] < arc[j] + SEAM_TANGENT_MM {
        after += 1;
    }
    let chord = tips[after] - tips[before];
    Seam {
        index: j,
        tangent: (chord.hypot() > COINCIDENT_MM).then_some(chord),
    }
}
