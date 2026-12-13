//! The stock record of `0161` slice 11 that a project may still hold (`specs/5mrn-cnc-stock-on-canvas`
//! criterion 10, `adrs.md` ST4): read once at open and turned into a rectangle stock object.
//! Nothing writes this record any more; it goes with the release cut of the preview files.

use curvyo_document_core::{DocumentSize, Length};
use serde_json::Value;

use crate::checks::EDGE_TOLERANCE_MM;
use crate::stock::{
    DEFAULT_INTO_BED_MM, DEFAULT_THICKNESS_MM, MAX_INTO_BED_MM, MIN_THICKNESS_MM, um,
};

/// The old page register (`0161` criterion 130).
pub const LEGACY_STOCK_FIELD: &str = "stock";

const DEFAULT_WIDTH_MM: f64 = 200.0;
const DEFAULT_LENGTH_MM: f64 = 150.0;
/// The narrowest stock side, in mm.
const MIN_SIDE_MM: f64 = 1.0;

/// The old stock: an axis-aligned board from its front-left corner in work mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegacyStock {
    /// Along X.
    pub width: Length,
    /// Along Y.
    pub length: Length,
    /// Its thickness.
    pub thickness: Length,
    /// Its front-left corner from work zero.
    pub x: Length,
    /// Its front-left corner from work zero.
    pub y: Length,
    /// How far a through-cut may go below its bottom.
    pub into_bed: Length,
}

impl LegacyStock {
    /// The default board of the old Stock switch on a machine of `work_area` and `z_travel`.
    fn default_for(work_area: DocumentSize, z_travel: Length) -> Self {
        Self {
            width: Length::from_mm(DEFAULT_WIDTH_MM.min(work_area.width.as_mm())),
            length: Length::from_mm(DEFAULT_LENGTH_MM.min(work_area.height.as_mm())),
            thickness: Length::from_mm(DEFAULT_THICKNESS_MM.min(z_travel.as_mm())),
            x: Length::from_mm(0.0),
            y: Length::from_mm(0.0),
            into_bed: Length::from_mm(DEFAULT_INTO_BED_MM),
        }
    }

    /// Whether the board lies inside `work_area` and above `z_travel` with every value in range.
    fn fits(&self, work_area: DocumentSize, z_travel: Length) -> bool {
        let t = EDGE_TOLERANCE_MM;
        let (w, h) = (work_area.width.as_mm(), work_area.height.as_mm());
        let side = |v: Length| v.as_mm().is_finite() && v.as_mm() >= MIN_SIDE_MM - t;
        let corner = |v: Length| v.as_mm().is_finite() && v.as_mm() >= -t;
        side(self.width)
            && side(self.length)
            && corner(self.x)
            && corner(self.y)
            && self.x.as_mm() + self.width.as_mm() <= w + t
            && self.y.as_mm() + self.length.as_mm() <= h + t
            && (MIN_THICKNESS_MM - t..=z_travel.as_mm() + t).contains(&self.thickness.as_mm())
            && (-t..=MAX_INTO_BED_MM + t).contains(&self.into_bed.as_mm())
    }

    /// The stored old `value` (`0161` criterion 130), as it read then: a value off its range, or a
    /// board outside the work area, reads as the default board.
    #[must_use]
    pub fn read(value: &Value, work_area: DocumentSize, z_travel: Length) -> Self {
        let mm = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_f64)
                .map(|v| Length::from_mm(um(v)))
        };
        let read = (|| {
            Some(Self {
                width: mm("width_mm")?,
                length: mm("length_mm")?,
                thickness: mm("thickness_mm")?,
                x: mm("x_mm")?,
                y: mm("y_mm")?,
                into_bed: mm("into_bed_mm")?,
            })
        })();
        match read {
            Some(stock) if stock.fits(work_area, z_travel) => stock,
            _ => Self::default_for(work_area, z_travel),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn c10_the_old_record_reads_as_before_and_a_damaged_one_as_the_default_board() {
        let area = DocumentSize::from_mm(300.0, 300.0);
        let z = Length::from_mm(80.0);
        let stored = json!({"width_mm": 120.0, "length_mm": 80.0, "thickness_mm": 12.5, "x_mm": 10.0, "y_mm": 20.0, "into_bed_mm": 0.5});
        let s = LegacyStock::read(&stored, area, z);
        assert_eq!(
            (s.width.as_mm(), s.length.as_mm(), s.x.as_mm(), s.y.as_mm()),
            (120.0, 80.0, 10.0, 20.0)
        );
        assert_eq!((s.thickness.as_mm(), s.into_bed.as_mm()), (12.5, 0.5));
        let mut outside = stored;
        outside["x_mm"] = json!(250);
        assert_eq!(
            LegacyStock::read(&outside, area, z),
            LegacyStock::default_for(area, z)
        );
    }
}
