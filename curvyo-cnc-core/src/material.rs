//! A CNC material: a named record holding a cutting-speed range, a feed-per-tooth range and a note,
//! the same for every cutter and machine (`specs/hhhm-cnc-materials` criteria 1, 4, `adrs.md`
//! MR1, MR2, MR10, MR11).

use serde_json::{Value, json};

use crate::tool_feeds::tool_name;
use crate::units::{CuttingSpeed, FeedPerTooth, Span};

/// The register field of the page's stored CNC material (`x.curvyo.cnc.material_copy`,
/// `adrs.md` MR11): `{ id, name, modified, cutting_m_min, fz_mm, note }`, present only while the
/// page's Material is a CNC material.
pub const MATERIAL_COPY_FIELD: &str = "material_copy";
/// The register field of the page's safe-range position (`x.curvyo.cnc.safe_range`), a whole
/// percent; absent reads 25 (criterion 12, `adrs.md` MR11).
pub const SAFE_RANGE_FIELD: &str = "safe_range";
/// The longest note, in characters (criterion 1).
pub const MAX_NOTE_CHARS: usize = 200;

/// A number from typed text: whole numbers and decimals, thousands commas and spaces ignored.
fn number(text: &str) -> Option<f64> {
    let cleaned: String = text.chars().filter(|c| *c != ',' && *c != ' ').collect();
    cleaned.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// `n` rounded half up to a whole `u64`, `None` for a negative or absurd number.
fn rounded(n: f64) -> Option<u64> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: checked to be non-negative and far below u64 first
    ((0.0..=1e12).contains(&n)).then(|| (n + 0.5).floor() as u64)
}

/// The refusal texts of the two ranges (criterion 1), the range always named.
const CUTTING_BOUNDS: &str = "Cutting speed is 1 to 2,000 m/min.";
const FZ_BOUNDS: &str = "Feed per tooth is 0.001 to 2 mm.";

/// A typed cutting speed, rounded to whole m/min (a decimal is rounded, never refused).
fn cutting_of(text: &str) -> Result<CuttingSpeed, String> {
    let n = number(text).ok_or("Enter a number.")?;
    rounded(n)
        .and_then(CuttingSpeed::new)
        .ok_or_else(|| CUTTING_BOUNDS.to_owned())
}

/// A typed feed per tooth, rounded to three decimals (whole micrometres, half up).
fn fz_of(text: &str) -> Result<FeedPerTooth, String> {
    let n = number(text).ok_or("Enter a number.")?;
    rounded(n * 1_000.0)
        .and_then(FeedPerTooth::from_um)
        .ok_or_else(|| FZ_BOUNDS.to_owned())
}

/// A feed per tooth as three-decimal text: 100 um as "0.100".
fn fz_shown(fz: FeedPerTooth) -> String {
    format!("{:.3}", fz.mm())
}

/// A CNC material: a record of the library, a starter, or the copy a page stores.
#[derive(Debug, Clone, PartialEq)]
pub struct CncMaterial {
    /// Its id (a UUID, or a starter's `builtin-` id).
    pub id: String,
    /// When it last changed, ms since the epoch: the sync merge's clock.
    pub modified: i64,
    /// Its name, 1 to 40 characters.
    pub name: String,
    /// Its cutting speed in m/min over all cutter sizes.
    pub cutting: Span<CuttingSpeed>,
    /// Its feed per tooth over all cutter sizes.
    pub fz: Span<FeedPerTooth>,
    /// A free note beside the ranges, at most 200 characters; it has no function.
    pub note: String,
}

/// The ranges and the note of a material as stored, read from their JSON.
pub(crate) type Body = (Span<CuttingSpeed>, Span<FeedPerTooth>, String);

impl CncMaterial {
    /// A new material with Softwood's numbers (criterion 4): never half empty.
    #[must_use]
    pub fn new(id: &str, name: &str, modified: i64) -> Self {
        // invariant: 300 to 500 m/min and 0.025 to 0.1 mm lie within their units' ranges
        let cutting = CuttingSpeed::new(300)
            .zip(CuttingSpeed::new(500))
            .and_then(|(min, max)| Span::new(min, max));
        let fz = FeedPerTooth::from_um(25)
            .zip(FeedPerTooth::from_um(100))
            .and_then(|(min, max)| Span::new(min, max));
        Self {
            id: id.to_owned(),
            modified,
            name: name.to_owned(),
            cutting: cutting.unwrap_or_else(|| unreachable!()),
            fz: fz.unwrap_or_else(|| unreachable!()),
            note: String::new(),
        }
    }

    /// The material renamed from typed text (criterion 1).
    ///
    /// # Errors
    /// "Name is 1 to 40 characters."
    pub fn renamed(&self, text: &str) -> Result<Self, String> {
        let mut out = self.clone();
        out.name = tool_name(text)?;
        Ok(out)
    }

    /// The material with `field` set from the typed `text`: `cutting_min`, `cutting_max`,
    /// `fz_min`, `fz_max` or `note`, or a whole range as `cutting` or `fz` with the text
    /// "min:max" (the range editor's pair commit, one edit). A decimal is rounded, never refused.
    ///
    /// # Errors
    /// The range text (criterion 1, nothing is clamped); empty for an unknown field.
    pub fn edit(&self, field: &str, text: &str) -> Result<Self, String> {
        let mut out = self.clone();
        match field {
            "cutting_min" | "cutting_max" | "cutting" => {
                let (min, max) = ends(field, "cutting", text, cutting_of)?;
                let (min, max) = (
                    min.unwrap_or(self.cutting.min()),
                    max.unwrap_or(self.cutting.max()),
                );
                out.cutting = Span::new(min, max).ok_or_else(|| {
                    if field == "cutting_max" {
                        format!("Cutting speed max is at least min ({} m/min).", min.get())
                    } else {
                        format!("Cutting speed min is at most max ({} m/min).", max.get())
                    }
                })?;
            }
            "fz_min" | "fz_max" | "fz" => {
                let (min, max) = ends(field, "fz", text, fz_of)?;
                let (min, max) = (min.unwrap_or(self.fz.min()), max.unwrap_or(self.fz.max()));
                out.fz = Span::new(min, max).ok_or_else(|| {
                    if field == "fz_max" {
                        format!("Feed per tooth max is at least min ({} mm).", fz_shown(min))
                    } else {
                        format!("Feed per tooth min is at most max ({} mm).", fz_shown(max))
                    }
                })?;
            }
            "note" => {
                let note = text.trim();
                if note.chars().count() > MAX_NOTE_CHARS {
                    return Err("Note is at most 200 characters.".to_owned());
                }
                note.clone_into(&mut out.note);
            }
            _ => return Err(String::new()),
        }
        Ok(out)
    }

    /// The stored ranges and note as the record body and the page copy hold them:
    /// `cutting_m_min` as `[min, max]` whole m/min, `fz_mm` as `[min, max]` mm, `note`.
    #[must_use]
    pub(crate) fn body_json(&self) -> (Value, Value) {
        (
            json!([self.cutting.min().get(), self.cutting.max().get()]),
            json!([self.fz.min().mm(), self.fz.max().mm()]),
        )
    }

    /// The ranges and note `cutting`, `fz` and `note` hold.
    ///
    /// # Errors
    /// One reason for a value out of its range, a minimum above its maximum, a feed per tooth
    /// that is not a whole micrometre or a note over 200 characters.
    pub(crate) fn read_body(cutting: &Value, fz: &Value, note: &str) -> Result<Body, &'static str> {
        let pair = |value: &Value| -> Option<[f64; 2]> {
            let items = value.as_array().filter(|a| a.len() == 2)?;
            Some([items[0].as_f64()?, items[1].as_f64()?])
        };
        let [c0, c1] = pair(cutting).ok_or("A range is not a pair of numbers.")?;
        let [f0, f1] = pair(fz).ok_or("A range is not a pair of numbers.")?;
        let whole = |n: f64| ((n - n.round()).abs() < 1e-9).then(|| rounded(n)).flatten();
        let speed = |n: f64| whole(n).and_then(CuttingSpeed::new);
        let (Some(c0), Some(c1)) = (speed(c0), speed(c1)) else {
            return Err("A cutting speed is out of its range.");
        };
        let (Some(f0), Some(f1)) = (FeedPerTooth::from_mm(f0), FeedPerTooth::from_mm(f1)) else {
            return Err("A feed per tooth is out of its range or not a whole micrometre.");
        };
        let cutting = Span::new(c0, c1).ok_or("A minimum is above its maximum.")?;
        let fz = Span::new(f0, f1).ok_or("A minimum is above its maximum.")?;
        if note.chars().count() > MAX_NOTE_CHARS {
            return Err("The note is over 200 characters.");
        }
        Ok((cutting, fz, note.to_owned()))
    }

    /// The page's stored copy: `{ id, name, modified, cutting_m_min, fz_mm, note }` (MR11).
    #[must_use]
    pub fn copy_json(&self) -> Value {
        let (cutting, fz) = self.body_json();
        json!({
            "id": self.id,
            "name": self.name,
            "modified": self.modified,
            "cutting_m_min": cutting,
            "fz_mm": fz,
            "note": self.note,
        })
    }

    /// The copy `value` holds; `None` for a copy without an id, a valid name or valid ranges
    /// (it is ignored and counted, and the page runs on its Default numbers, MR11).
    #[must_use]
    pub fn of_copy_json(value: &Value) -> Option<Self> {
        let map = value.as_object()?;
        let id = map.get("id")?.as_str().filter(|id| !id.is_empty())?;
        let name = tool_name(map.get("name")?.as_str()?).ok()?;
        let modified = map.get("modified").and_then(Value::as_i64).unwrap_or(0);
        let note = map.get("note").and_then(Value::as_str).unwrap_or_default();
        let (cutting, fz, note) =
            Self::read_body(map.get("cutting_m_min")?, map.get("fz_mm")?, note).ok()?;
        Some(Self {
            id: id.to_owned(),
            modified,
            name,
            cutting,
            fz,
            note,
        })
    }
}

/// The two ends a range edit gives: the field names which end (or both, as "min:max").
fn ends<T>(
    field: &str,
    range: &str,
    text: &str,
    read: impl Fn(&str) -> Result<T, String>,
) -> Result<(Option<T>, Option<T>), String> {
    if field == range {
        let (min, max) = text.split_once(':').ok_or("Enter two numbers.")?;
        return Ok((Some(read(min)?), Some(read(max)?)));
    }
    let value = read(text)?;
    Ok(if field.ends_with("_min") {
        (Some(value), None)
    } else {
        (None, Some(value))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mdf() -> CncMaterial {
        CncMaterial::new("m1", "MDF", 1)
    }

    /// Criterion 1: a value outside its range and a minimum above its maximum are refused with
    /// the range in the text; nothing is clamped.
    #[test]
    fn c1_a_typed_number_outside_its_range_is_refused_with_the_range_and_never_clamped() {
        let m = mdf();
        let cases = [
            ("cutting_min", "0", "Cutting speed is 1 to 2,000 m/min."),
            ("cutting_max", "2001", "Cutting speed is 1 to 2,000 m/min."),
            ("cutting_min", "x", "Enter a number."),
            ("fz_min", "0.0004", "Feed per tooth is 0.001 to 2 mm."),
            ("fz_max", "2.1", "Feed per tooth is 0.001 to 2 mm."),
            (
                "cutting_min",
                "501",
                "Cutting speed min is at most max (500 m/min).",
            ),
            (
                "cutting_max",
                "299",
                "Cutting speed max is at least min (300 m/min).",
            ),
            (
                "fz_min",
                "0.2",
                "Feed per tooth min is at most max (0.100 mm).",
            ),
            (
                "fz_max",
                "0.02",
                "Feed per tooth max is at least min (0.025 mm).",
            ),
            (
                "cutting",
                "600:500",
                "Cutting speed min is at most max (500 m/min).",
            ),
            ("fz", "0.3", "Enter two numbers."),
        ];
        for (field, text, message) in cases {
            assert_eq!(
                m.edit(field, text),
                Err(message.to_owned()),
                "{field} {text}"
            );
        }
        assert_eq!(m, mdf(), "nothing was written");
        assert_eq!(
            m.edit("cutting_min", "1"),
            Ok(CncMaterial {
                cutting: Span::new(
                    CuttingSpeed::new(1).unwrap(),
                    CuttingSpeed::new(500).unwrap()
                )
                .unwrap(),
                ..mdf()
            })
        );
        assert_eq!(m.edit("depth", "1"), Err(String::new()));
        assert_eq!(m.renamed("  ").unwrap_err(), "Name is 1 to 40 characters.");
        assert_eq!(
            m.renamed(&"x".repeat(41)).unwrap_err(),
            "Name is 1 to 40 characters."
        );
        assert_eq!(m.renamed(" Birch ").unwrap().name, "Birch");
    }

    /// Criterion 1 and UX RE1: a pair is committed whole in either order, a decimal is rounded.
    #[test]
    fn c1_a_pair_commits_whole_and_a_decimal_is_rounded_half_up() {
        let m = mdf().edit("cutting", "600:800").unwrap();
        assert_eq!((m.cutting.min().get(), m.cutting.max().get()), (600, 800));
        let m = m.edit("fz", "0.0613:0.5").unwrap();
        assert_eq!((m.fz.min().um(), m.fz.max().um()), (61, 500));
        assert_eq!(
            mdf()
                .edit("cutting_min", "312.5")
                .unwrap()
                .cutting
                .min()
                .get(),
            313
        );
        let m = m.edit("note", "  best with air  ").unwrap();
        assert_eq!(m.note, "best with air");
        assert_eq!(
            m.edit("note", &"n".repeat(201)),
            Err("Note is at most 200 characters.".to_owned())
        );
        assert!(m.edit("note", &"n".repeat(200)).is_ok());
    }

    /// Criterion 4: a new material takes Softwood's numbers.
    #[test]
    fn c4_a_new_material_has_softwoods_numbers() {
        let m = mdf();
        assert_eq!((m.cutting.min().get(), m.cutting.max().get()), (300, 500));
        assert_eq!(
            (m.fz.min().um(), m.fz.max().um(), m.note.as_str()),
            (25, 100, "")
        );
    }

    /// Criterion 20: the page copy round trips; a damaged copy is ignored.
    #[test]
    fn c20_the_copy_codec_round_trips_and_ignores_a_damaged_copy() {
        let m = mdf()
            .edit("note", "a note")
            .unwrap()
            .edit("fz_min", "0.03")
            .unwrap();
        assert_eq!(CncMaterial::of_copy_json(&m.copy_json()), Some(m.clone()));
        let mut bad = m.copy_json();
        bad["cutting_m_min"] = json!([600, 500]);
        assert_eq!(CncMaterial::of_copy_json(&bad), None, "min above max");
        let mut bad = m.copy_json();
        bad["fz_mm"] = json!([0.0305, 0.1]);
        assert_eq!(
            CncMaterial::of_copy_json(&bad),
            None,
            "not a whole micrometre"
        );
        let mut bad = m.copy_json();
        bad["note"] = json!("n".repeat(201));
        assert_eq!(CncMaterial::of_copy_json(&bad), None);
        assert_eq!(CncMaterial::of_copy_json(&json!({"name": "MDF"})), None);
        assert_eq!(
            CncMaterial::of_copy_json(&json!({"id": "x", "name": " "})),
            None
        );
        // The old per-kind body is no copy of this model: it is ignored.
        assert_eq!(
            CncMaterial::of_copy_json(&json!({"id": "x", "name": "MDF", "rows": {}})),
            None
        );
    }
}
