//! The stock of a CNC page (`specs/5mrn-cnc-stock-on-canvas` criteria 2, 5, 7 and 10, `adrs.md`
//! ST1): the page register that names the object which is the stock, with its thickness.

use curvyo_document_core::Length;
use serde_json::{Map, Value, json};

use crate::stock_region::StockRegion;

/// The page register of the stock object (ST1), absent while the page has no stock.
pub const STOCK_OBJECT_FIELD: &str = "stock_object";
/// The default thickness, in mm (criterion 5).
pub const DEFAULT_THICKNESS_MM: f64 = 10.0;
/// How far a through-cut may go below the stock by default, in mm (`0161` criterion 126).
pub const DEFAULT_INTO_BED_MM: f64 = 0.3;
/// The most Into the bed takes, in mm.
pub const MAX_INTO_BED_MM: f64 = 2.0;
/// The thinnest stock, in mm.
pub const MIN_THICKNESS_MM: f64 = 0.1;

/// A number without a trailing ".0" (the field messages).
pub(crate) fn shown(n: f64) -> String {
    let n = (n * 10.0).round() / 10.0;
    if n.fract() == 0.0 {
        format!("{n:.0}")
    } else {
        format!("{n:.1}")
    }
}

/// `mm` rounded to whole micrometres.
pub(crate) fn um(mm: f64) -> f64 {
    (mm * 1_000.0).round() / 1_000.0
}

/// The stored register (ST1): the stock object's node in the `<peer>:<counter>` form, its
/// thickness and how far a cut may go below it.
#[derive(Debug, Clone, PartialEq)]
pub struct StockRegister {
    /// The node that is the stock.
    pub node: String,
    /// Its thickness; its bottom is at Z = −thickness.
    pub thickness: Length,
    /// How far a through-cut may go below its bottom (`0161` criterion 126).
    pub into_bed: Length,
}

/// What a stored register read as.
#[derive(Debug, Clone, PartialEq)]
pub struct StockRead {
    /// The register, its out-of-range values as their defaults.
    pub register: StockRegister,
    /// The thickness was out of range (the notice of criterion 10).
    pub thickness_damaged: bool,
    /// Into the bed was out of range.
    pub into_bed_damaged: bool,
}

impl StockRegister {
    /// The register of a fresh stock on `node` (criterion 2): the default values.
    #[must_use]
    pub fn new(node: String) -> Self {
        Self {
            node,
            thickness: Length::from_mm(DEFAULT_THICKNESS_MM),
            into_bed: Length::from_mm(DEFAULT_INTO_BED_MM),
        }
    }

    /// The stored `value` on a machine of `z_travel`: `None` without a node; a value off its range
    /// reads as its default, with which one did (ST1: nothing is rewritten on read).
    #[must_use]
    pub fn read(value: &Value, z_travel: Length) -> Option<StockRead> {
        let node = value.get("node")?.as_str()?.to_owned();
        let mm = |key: &str, default: f64, lo: f64, hi: f64| match value.get(key) {
            None => (default, false),
            Some(v) => match v.as_f64() {
                Some(n) if n.is_finite() && n >= lo - 1e-9 && n <= hi + 1e-9 => (um(n), false),
                _ => (default, true),
            },
        };
        let (thickness, thickness_damaged) = mm(
            "thickness_mm",
            DEFAULT_THICKNESS_MM,
            MIN_THICKNESS_MM,
            z_travel.as_mm(),
        );
        let (into_bed, into_bed_damaged) =
            mm("into_bed_mm", DEFAULT_INTO_BED_MM, 0.0, MAX_INTO_BED_MM);
        Some(StockRead {
            register: Self {
                node,
                thickness: Length::from_mm(thickness),
                into_bed: Length::from_mm(into_bed),
            },
            thickness_damaged,
            into_bed_damaged,
        })
    }

    /// The stored value: the two numbers only when they differ from their defaults
    /// (`docs/guides/format-features.md` rule 3).
    #[must_use]
    pub fn write(&self) -> Value {
        let mut out = Map::new();
        out.insert("node".to_owned(), json!(self.node));
        if (self.thickness.as_mm() - DEFAULT_THICKNESS_MM).abs() > 1e-9 {
            out.insert("thickness_mm".to_owned(), json!(self.thickness.as_mm()));
        }
        if (self.into_bed.as_mm() - DEFAULT_INTO_BED_MM).abs() > 1e-9 {
            out.insert("into_bed_mm".to_owned(), json!(self.into_bed.as_mm()));
        }
        Value::Object(out)
    }
}

/// The typed Thickness `text` on a machine of `z_travel` (criterion 5).
///
/// # Errors
/// "Thickness is 0.1 to 80 mm." for a value that does not read or lies outside the range.
pub fn typed_thickness(text: &str, z_travel: Length) -> Result<Length, String> {
    typed(text, MIN_THICKNESS_MM, z_travel.as_mm(), || {
        format!(
            "Thickness is {} to {} mm.",
            shown(MIN_THICKNESS_MM),
            shown(z_travel.as_mm())
        )
    })
}

/// The typed Into the bed `text` (criterion 5).
///
/// # Errors
/// "Into the bed is 0 to 2.0 mm." for a value that does not read or lies outside the range.
pub fn typed_into_bed(text: &str) -> Result<Length, String> {
    typed(text, 0.0, MAX_INTO_BED_MM, || {
        format!("Into the bed is 0 to {MAX_INTO_BED_MM:.1} mm.")
    })
}

fn typed(text: &str, lo: f64, hi: f64, message: impl Fn() -> String) -> Result<Length, String> {
    let text = text.trim().trim_end_matches("mm").trim().replace(',', "");
    text.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= lo - 1e-9 && *v <= hi + 1e-9)
        .map(|v| Length::from_mm(um(v)))
        .ok_or_else(message)
}

/// The stock of a CNC page as the checks read it: its region in work mm, its thickness and the
/// allowance below it (`0161` criteria 125 to 128 on the outline, ST6).
#[derive(Debug, Clone, PartialEq)]
pub struct Stock {
    /// The outline in work mm.
    pub region: StockRegion,
    /// Its thickness; its bottom is at Z = −thickness.
    pub thickness: Length,
    /// How far a through-cut may go below its bottom.
    pub into_bed: Length,
}

impl Stock {
    /// The deepest Depth an operation may take: Thickness plus Into the bed (criterion 126).
    #[must_use]
    pub fn depth_limit(&self) -> Length {
        Length::from_mm(um(self.thickness.as_mm() + self.into_bed.as_mm()))
    }

    /// The board's label (criterion 7): "Plywood · 10 mm", "Stock · 10 mm" for the Default
    /// material (`None`).
    #[must_use]
    pub fn label(&self, material: Option<&str>) -> String {
        format!(
            "{} · {} mm",
            material.unwrap_or("Stock"),
            shown(self.thickness.as_mm())
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z() -> Length {
        Length::from_mm(80.0)
    }

    #[test]
    fn c5_typed_values_are_held_to_their_ranges() {
        assert_eq!(typed_thickness("18", z()), Ok(Length::from_mm(18.0)));
        assert_eq!(
            typed_thickness("0", z()),
            Err("Thickness is 0.1 to 80 mm.".to_owned())
        );
        assert_eq!(
            typed_into_bed("3"),
            Err("Into the bed is 0 to 2.0 mm.".to_owned())
        );
        assert_eq!(typed_into_bed("0.5 mm"), Ok(Length::from_mm(0.5)));
    }

    #[test]
    fn c10_the_register_round_trips_writes_defaults_never_and_reads_damage_as_defaults() {
        let fresh = StockRegister::new("7:12".into());
        assert_eq!(fresh.write(), json!({"node": "7:12"}));
        let mut thick = fresh.clone();
        thick.thickness = Length::from_mm(18.0);
        let read = StockRegister::read(&thick.write(), z()).unwrap();
        assert_eq!(read.register, thick);
        assert!(!read.thickness_damaged && !read.into_bed_damaged);
        let damaged = StockRegister::read(
            &json!({"node": "7:12", "thickness_mm": 0, "into_bed_mm": 5}),
            z(),
        )
        .unwrap();
        assert_eq!(damaged.register, fresh);
        assert!(damaged.thickness_damaged && damaged.into_bed_damaged);
        assert_eq!(StockRegister::read(&json!({"thickness_mm": 4}), z()), None);
    }

    #[test]
    fn c7_the_label_names_the_material_and_the_thickness() {
        let region = StockRegion::from_rings(vec![vec![
            curvyo_document_core::Point::new(0.0, 0.0),
            curvyo_document_core::Point::new(10.0, 0.0),
            curvyo_document_core::Point::new(10.0, 10.0),
        ]])
        .unwrap();
        let stock = Stock {
            region,
            thickness: Length::from_mm(18.0),
            into_bed: Length::from_mm(0.3),
        };
        assert_eq!(stock.label(None), "Stock · 18 mm");
        assert_eq!(stock.label(Some("Plywood")), "Plywood · 18 mm");
        assert_eq!(stock.depth_limit().as_mm(), 18.3);
    }
}
