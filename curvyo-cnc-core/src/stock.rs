//! The optional stock of a CNC page (`specs/0161-cnc-output` criteria 124, 126 and 130, `adrs.md`
//! CN48): a board placed from work zero with Z 0 on its top, stored as one page register.

use curvyo_document_core::{DocumentSize, Length};
use serde_json::{Value, json};

use crate::checks::EDGE_TOLERANCE_MM;

/// The page register of the stock (criterion 130), absent while Stock is off.
pub const STOCK_FIELD: &str = "stock";

/// The default board (criterion 124): 200 x 150 x 10 mm, held to the work area and Z travel.
const DEFAULT_WIDTH_MM: f64 = 200.0;
const DEFAULT_LENGTH_MM: f64 = 150.0;
const DEFAULT_THICKNESS_MM: f64 = 10.0;
/// How far a through-cut may go below the stock by default, in mm (criterion 126).
const DEFAULT_INTO_BED_MM: f64 = 0.3;
/// The most Into the bed takes, in mm.
pub const MAX_INTO_BED_MM: f64 = 2.0;
/// The thinnest stock, in mm.
const MIN_THICKNESS_MM: f64 = 0.1;
/// The narrowest stock side, in mm.
const MIN_SIDE_MM: f64 = 1.0;

/// The stock of a CNC page: its size, its front-left corner in work mm and the allowance below
/// it (criterion 124).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stock {
    /// Along X.
    pub width: Length,
    /// Along Y.
    pub length: Length,
    /// Its thickness; its bottom is at Z = −thickness.
    pub thickness: Length,
    /// Its front-left corner from work zero (the page's front-left corner).
    pub x: Length,
    /// Its front-left corner from work zero.
    pub y: Length,
    /// How far a through-cut may go below its bottom (criterion 126).
    pub into_bed: Length,
}

/// A number without a trailing ".0" (the field messages).
fn shown(n: f64) -> String {
    let n = (n * 10.0).round() / 10.0;
    if n.fract() == 0.0 {
        format!("{n:.0}")
    } else {
        format!("{n:.1}")
    }
}

/// `mm` rounded to whole micrometres.
fn um(mm: f64) -> f64 {
    (mm * 1_000.0).round() / 1_000.0
}

impl Stock {
    /// The default stock on a machine with `work_area` and `z_travel` (criterion 124).
    #[must_use]
    pub fn default_for(work_area: DocumentSize, z_travel: Length) -> Self {
        Self {
            width: Length::from_mm(DEFAULT_WIDTH_MM.min(work_area.width.as_mm())),
            length: Length::from_mm(DEFAULT_LENGTH_MM.min(work_area.height.as_mm())),
            thickness: Length::from_mm(DEFAULT_THICKNESS_MM.min(z_travel.as_mm())),
            x: Length::from_mm(0.0),
            y: Length::from_mm(0.0),
            into_bed: Length::from_mm(DEFAULT_INTO_BED_MM),
        }
    }

    /// The deepest Depth an operation may take: Thickness plus Into the bed (criterion 126).
    #[must_use]
    pub fn depth_limit(&self) -> Length {
        Length::from_mm(um(self.thickness.as_mm() + self.into_bed.as_mm()))
    }

    /// The range of `field` (`width`, `length`, `x`, `y`, `thickness`, `into_bed`) that keeps
    /// the stock inside `work_area` and above `z_travel`, with its field name.
    fn range(
        &self,
        field: &str,
        work_area: DocumentSize,
        z_travel: Length,
    ) -> Option<(&'static str, f64, f64)> {
        let (w, h) = (work_area.width.as_mm(), work_area.height.as_mm());
        Some(match field {
            "width" => ("Width", MIN_SIDE_MM, w - self.x.as_mm()),
            "length" => ("Length", MIN_SIDE_MM, h - self.y.as_mm()),
            "x" => ("X", 0.0, w - self.width.as_mm()),
            "y" => ("Y", 0.0, h - self.length.as_mm()),
            "thickness" => ("Thickness", MIN_THICKNESS_MM, z_travel.as_mm()),
            "into_bed" => ("Into the bed", 0.0, MAX_INTO_BED_MM),
            _ => return None,
        })
    }

    /// The stock with `field` set to the typed `text` (criterion 124, UX 26.1).
    ///
    /// # Errors
    /// "Width is 1 to 300 mm." for a value that does not read or would put the stock outside
    /// the work area; an empty message for an unknown field.
    pub fn edit(
        &self,
        field: &str,
        text: &str,
        work_area: DocumentSize,
        z_travel: Length,
    ) -> Result<Self, String> {
        let (name, min, max) = self
            .range(field, work_area, z_travel)
            .ok_or_else(String::new)?;
        let text = text.trim().trim_end_matches("mm").trim().replace(',', "");
        let message = || {
            let max = if field == "into_bed" {
                format!("{max:.1}")
            } else {
                shown(max)
            };
            format!("{name} is {} to {max} mm.", shown(min))
        };
        let mm = text
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= min - 1e-9 && *v <= max + 1e-9)
            .ok_or_else(message)?;
        let mm = Length::from_mm(um(mm));
        let mut out = *self;
        match field {
            "width" => out.width = mm,
            "length" => out.length = mm,
            "x" => out.x = mm,
            "y" => out.y = mm,
            "thickness" => out.thickness = mm,
            _ => out.into_bed = mm,
        }
        Ok(out)
    }

    /// Whether the stock lies inside `work_area` and above `z_travel` with every value in its
    /// range.
    #[must_use]
    pub fn fits(&self, work_area: DocumentSize, z_travel: Length) -> bool {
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

    /// The stored stock `value` (criterion 130): `None` when absent; a value off its range, or a
    /// stock outside the work area, reads as the defaults, with whether it did (the notice).
    #[must_use]
    pub fn read(
        value: Option<&Value>,
        work_area: DocumentSize,
        z_travel: Length,
    ) -> (Option<Self>, bool) {
        let Some(value) = value else {
            return (None, false);
        };
        let default = Self::default_for(work_area, z_travel);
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
            Some(stock) if stock.fits(work_area, z_travel) => (Some(stock), false),
            _ => (Some(default), true),
        }
    }

    /// The stored value (criterion 130).
    #[must_use]
    pub fn write(&self) -> Value {
        json!({
            "width_mm": self.width.as_mm(),
            "length_mm": self.length.as_mm(),
            "thickness_mm": self.thickness.as_mm(),
            "x_mm": self.x.as_mm(),
            "y_mm": self.y.as_mm(),
            "into_bed_mm": self.into_bed.as_mm(),
        })
    }

    /// The board's label (criterion 125): "Plywood · 10 mm", "Stock · 10 mm" for the Default
    /// material (`None`).
    #[must_use]
    pub fn label(&self, material: Option<&str>) -> String {
        format!(
            "{} · {} mm",
            material.unwrap_or("Stock"),
            shown(self.thickness.as_mm())
        )
    }

    /// Whether a tool of radius `r` at work point `(x, y)` lies inside the stock rectangle
    /// (criterion 127), within [`EDGE_TOLERANCE_MM`].
    #[must_use]
    pub fn holds_disc(&self, x: f64, y: f64, r: f64) -> bool {
        let t = EDGE_TOLERANCE_MM;
        let (x0, y0) = (self.x.as_mm(), self.y.as_mm());
        let (x1, y1) = (x0 + self.width.as_mm(), y0 + self.length.as_mm());
        x - r >= x0 - t && x + r <= x1 + t && y - r >= y0 - t && y + r <= y1 + t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> DocumentSize {
        DocumentSize::from_mm(300.0, 300.0)
    }

    fn z() -> Length {
        Length::from_mm(80.0)
    }

    #[test]
    fn c124_the_default_fits_the_work_area_and_the_z_travel() {
        let s = Stock::default_for(area(), z());
        assert_eq!(
            (s.width.as_mm(), s.length.as_mm(), s.thickness.as_mm()),
            (200.0, 150.0, 10.0)
        );
        assert_eq!(s.into_bed.as_mm(), 0.3);
        let small = Stock::default_for(DocumentSize::from_mm(120.0, 100.0), Length::from_mm(5.0));
        assert_eq!(
            (
                small.width.as_mm(),
                small.length.as_mm(),
                small.thickness.as_mm()
            ),
            (120.0, 100.0, 5.0)
        );
        assert_eq!(s.depth_limit().as_mm(), 10.3);
    }

    #[test]
    fn c124_a_value_that_puts_the_stock_outside_is_refused_with_its_range() {
        let s = Stock::default_for(area(), z());
        assert_eq!(
            s.edit("width", "0", area(), z()),
            Err("Width is 1 to 300 mm.".to_owned())
        );
        assert_eq!(
            s.edit("x", "150", area(), z()),
            Err("X is 0 to 100 mm.".to_owned())
        );
        assert_eq!(
            s.edit("y", "151", area(), z()),
            Err("Y is 0 to 150 mm.".to_owned())
        );
        assert_eq!(
            s.edit("thickness", "0", area(), z()),
            Err("Thickness is 0.1 to 80 mm.".to_owned())
        );
        assert_eq!(
            s.edit("into_bed", "3", area(), z()),
            Err("Into the bed is 0 to 2.0 mm.".to_owned())
        );
        let moved = s.edit("x", "100 mm", area(), z()).unwrap();
        assert_eq!(moved.x.as_mm(), 100.0);
        assert_eq!(
            moved.edit("width", "201", area(), z()),
            Err("Width is 1 to 200 mm.".to_owned())
        );
        assert_eq!(s.edit("depth", "1", area(), z()), Err(String::new()));
    }

    #[test]
    fn c130_the_stock_round_trips_and_a_damaged_one_reads_as_the_defaults() {
        let s = Stock::default_for(area(), z())
            .edit("thickness", "12.5", area(), z())
            .unwrap();
        assert_eq!(Stock::read(Some(&s.write()), area(), z()), (Some(s), false));
        assert_eq!(Stock::read(None, area(), z()), (None, false));
        let mut thin = s.write();
        thin["thickness_mm"] = json!(0);
        assert_eq!(
            Stock::read(Some(&thin), area(), z()),
            (Some(Stock::default_for(area(), z())), true)
        );
        let mut outside = s.write();
        outside["x_mm"] = json!(250);
        assert!(Stock::read(Some(&outside), area(), z()).1);
    }

    #[test]
    fn c125_c127_the_label_and_the_tool_inside_the_stock() {
        let s = Stock::default_for(area(), z());
        assert_eq!(s.label(None), "Stock · 10 mm");
        assert_eq!(s.label(Some("Plywood")), "Plywood · 10 mm");
        assert!(s.holds_disc(1.5, 1.5, 1.5));
        assert!(!s.holds_disc(1.0, 50.0, 1.5));
        assert!(!s.holds_disc(199.0, 50.0, 1.5));
    }
}
