//! The needle points of a stitch list that fall outside an embroidery page's work area, which is
//! centred on the DST origin (`specs/0160-embroidery` `adrs.md` EM7, EM10).

use curvyo_document_core::DocumentSize;

use crate::stitch::{Stitch, StitchKind};

/// Whether `stitch` is a needle point outside `field` centred on the origin.
fn is_outside(field: DocumentSize, stitch: &Stitch) -> bool {
    if stitch.kind != StitchKind::Normal {
        return false;
    }
    // Stitch points are tenths of a mm; half the side in tenths.
    let half = |mm: f64| mm * 5.0;
    f64::from(stitch.at.x.get()).abs() > half(field.width.as_mm())
        || f64::from(stitch.at.y.get()).abs() > half(field.height.as_mm())
}

/// The indices of the stitches of `stitches` outside `field` (the page) centred on the origin.
#[must_use]
pub fn outside_field(stitches: &[Stitch], field: DocumentSize) -> Vec<usize> {
    stitches
        .iter()
        .enumerate()
        .filter(|(_, s)| is_outside(field, s))
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stitch::StitchPoint;

    #[test]
    fn a_point_past_the_centred_field_is_outside() {
        let at = |x, y| Stitch {
            at: StitchPoint::new(x, y),
            kind: StitchKind::Normal,
        };
        let area = DocumentSize::from_mm(100.0, 100.0);
        assert!(!is_outside(area, &at(500, -500)), "on the edge");
        assert!(is_outside(area, &at(510, 0)), "1 mm past it");
        assert_eq!(outside_field(&[at(0, 0), at(0, 501)], area), [1]);
    }
}
