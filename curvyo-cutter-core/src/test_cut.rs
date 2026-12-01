//! The test cut of an HPGL plotter page (`specs/0159-cutting-plotter` criteria 61, 62, 65,
//! `adrs.md` PL22): its fields in `op_options` with damage read as the defaults, the cells'
//! pressures and shapes, and the Best and Second best marks.

use curvyo_document_core::Point;
use serde_json::{Map, Value};

use crate::job::{JobItem, JobOperation};
use crate::numbers::{Passes, PressurePct, SpeedMmS};
use crate::operation::{CutterSettings, KEY_PASSES, KEY_SPEED, OpKind};
use crate::operation_options::PathOptions;

/// The stored `op_kind` of a test cut.
pub const TEST_CUT_KIND: &str = "test_cut";
/// A cell's square side, mm.
pub const CELL_MM: f64 = 10.0;
/// The triangle's side inside a cell, mm.
pub const TRIANGLE_MM: f64 = 6.0;
/// The gap between two cells, mm.
pub const CELL_GAP_MM: f64 = 4.0;

const KEY_CELLS: &str = "cells";
const KEY_FROM: &str = "pressure_from_pct";
const KEY_TO: &str = "pressure_to_pct";
const KEY_TEST_ID: &str = "test_id";
const KEY_MARKS: &str = "marks";

/// The defaults of a new test cut (criterion 61).
const DEFAULT_CELLS: u8 = 5;
const DEFAULT_FROM: u8 = 20;
const DEFAULT_TO: u8 = 60;

/// A mark of the result table (criterion 62): two kinds only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestMark {
    /// Best.
    Best,
    /// Second best.
    Second,
}

impl TestMark {
    /// The mark a stored or pressed key names (`best`, `second`).
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        match key {
            "best" => Some(Self::Best),
            "second" => Some(Self::Second),
            _ => None,
        }
    }
}

/// The fields of one test cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestCutFields {
    /// Cells, 1 to 10.
    pub cells: u8,
    /// The first cell's Pressure.
    pub pressure_from: PressurePct,
    /// The last cell's Pressure, at least `pressure_from`.
    pub pressure_to: PressurePct,
    /// Every cell's Speed.
    pub speed: SpeedMmS,
    /// Every cell's Passes.
    pub passes: Passes,
    /// The test id.
    pub test_id: String,
    /// The Best cell.
    pub best: Option<u8>,
    /// The Second best cell.
    pub second: Option<u8>,
}

fn pct(n: u8) -> PressurePct {
    // invariant: the defaults lie within 1 to 100.
    PressurePct::new(u64::from(n)).unwrap_or_else(|| unreachable!())
}

impl TestCutFields {
    /// A new test cut's fields: 5 cells from 20 to 60 %, Speed and Passes of `first_cut` (the
    /// page's first Cut, else the profile's defaults).
    #[must_use]
    pub fn new(first_cut: CutterSettings, test_id: &str) -> Self {
        Self {
            cells: DEFAULT_CELLS,
            pressure_from: pct(DEFAULT_FROM),
            pressure_to: pct(DEFAULT_TO),
            speed: first_cut.speed,
            passes: first_cut.passes,
            test_id: test_id.to_owned(),
            best: None,
            second: None,
        }
    }

    /// The fields stored in `options`; each damaged value (Cells off 1 to 10, From above To, a
    /// number off its range or a Speed above `max_speed`) reads as its default from `defaults`,
    /// counted (criterion 65).
    #[must_use]
    pub fn read(
        options: &Map<String, Value>,
        defaults: &Self,
        max_speed: SpeedMmS,
    ) -> (Self, usize) {
        let mut damaged = 0;
        let mut out = defaults.clone();
        let n = |key: &str| options.get(key).map(Value::as_u64);
        match n(KEY_CELLS) {
            Some(Some(c)) if (1..=10).contains(&c) => out.cells = u8::try_from(c).unwrap_or(5),
            None => {}
            _ => damaged += 1,
        }
        let from = n(KEY_FROM).flatten().and_then(PressurePct::new);
        let to = n(KEY_TO).flatten().and_then(PressurePct::new);
        match (from, to) {
            (Some(from), Some(to)) if from <= to => {
                out.pressure_from = from;
                out.pressure_to = to;
            }
            _ if options.get(KEY_FROM).is_none() && options.get(KEY_TO).is_none() => {}
            _ => damaged += 1,
        }
        match n(KEY_SPEED) {
            Some(Some(s)) if SpeedMmS::new(s).is_some_and(|s| s <= max_speed) => {
                out.speed = SpeedMmS::new(s).unwrap_or(defaults.speed);
            }
            None => {}
            _ => damaged += 1,
        }
        match n(KEY_PASSES) {
            Some(Some(p)) if Passes::new(p).is_some() => {
                out.passes = Passes::new(p).unwrap_or(Passes::ONE);
            }
            None => {}
            _ => damaged += 1,
        }
        if let Some(id) = options.get(KEY_TEST_ID).and_then(Value::as_str) {
            id.clone_into(&mut out.test_id);
        }
        let marks = options.get(KEY_MARKS).and_then(Value::as_object);
        let mark = |key: &str| {
            marks
                .and_then(|m| m.get(key))
                .and_then(Value::as_u64)
                .and_then(|c| u8::try_from(c).ok())
                .filter(|c| *c < out.cells)
        };
        out.best = mark("best");
        out.second = mark("second").filter(|c| Some(*c) != out.best);
        (out, damaged)
    }

    /// The `op_options` map.
    #[must_use]
    pub fn write(&self) -> Map<String, Value> {
        let mut map = Map::new();
        map.insert(KEY_CELLS.into(), Value::from(self.cells));
        map.insert(KEY_FROM.into(), Value::from(self.pressure_from.get()));
        map.insert(KEY_TO.into(), Value::from(self.pressure_to.get()));
        map.insert(KEY_SPEED.into(), Value::from(self.speed.get()));
        map.insert(KEY_PASSES.into(), Value::from(self.passes.get()));
        map.insert(KEY_TEST_ID.into(), Value::from(self.test_id.clone()));
        let mut marks = Map::new();
        if let Some(best) = self.best {
            marks.insert("best".into(), Value::from(best));
        }
        if let Some(second) = self.second {
            marks.insert("second".into(), Value::from(second));
        }
        map.insert(KEY_MARKS.into(), Value::Object(marks));
        map
    }

    /// Each cell's Pressure, left to right, in equal steps from From to To, rounded half up.
    #[must_use]
    pub fn pressures(&self) -> Vec<PressurePct> {
        let from = f64::from(self.pressure_from.get());
        let to = f64::from(self.pressure_to.get());
        let steps = f64::from(self.cells.saturating_sub(1).max(1));
        (0..self.cells)
            .map(|i| {
                let p = (to - from).mul_add(f64::from(i) / steps, from).round();
                // invariant: p lies between From and To, both 1 to 100.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                PressurePct::new(p as u64).unwrap_or(self.pressure_from)
            })
            .collect()
    }

    /// The numbers of cell `index`.
    #[must_use]
    pub fn cell_settings(&self, index: u8) -> CutterSettings {
        let pressures = self.pressures();
        CutterSettings {
            pressure: pressures
                .get(usize::from(index))
                .copied()
                .unwrap_or(self.pressure_from),
            speed: self.speed,
            passes: self.passes,
        }
    }

    /// The fields with `field` (`cells`, `pressure_from`, `pressure_to`, `speed`, `passes`) set
    /// to the typed `text` (UX 21.3, 21.5); a mark past the new Cells goes.
    ///
    /// # Errors
    /// The field message.
    pub fn edit(&self, field: &str, text: &str, max_speed: SpeedMmS) -> Result<Self, String> {
        let n: u64 = text
            .trim()
            .parse()
            .map_err(|_| "Enter a whole number.".to_owned())?;
        let pressure = || PressurePct::new(n).ok_or_else(|| "Pressure is 1 to 100 %.".to_owned());
        let mut out = self.clone();
        match field {
            "cells" => {
                out.cells = u8::try_from(n)
                    .ok()
                    .filter(|c| (1..=10).contains(c))
                    .ok_or_else(|| "Cells is 1 to 10.".to_owned())?;
            }
            "pressure_from" => out.pressure_from = pressure()?,
            "pressure_to" => out.pressure_to = pressure()?,
            "speed" => {
                out.speed = SpeedMmS::new(n)
                    .filter(|s| *s <= max_speed)
                    .ok_or_else(|| format!("Speed is 1 to {} mm/s.", max_speed.get()))?;
            }
            "passes" => {
                out.passes = Passes::new(n).ok_or_else(|| "Passes is 1 to 10.".to_owned())?;
            }
            _ => return Err(String::new()),
        }
        if out.pressure_from > out.pressure_to {
            return Err("Pressure from is at most Pressure to.".to_owned());
        }
        out.best = out.best.filter(|c| *c < out.cells);
        out.second = out.second.filter(|c| *c < out.cells);
        Ok(out)
    }

    /// The fields with `mark` on `cell` (criterion 62): a press on the marked cell clears it; a
    /// cell holds one mark. `None` for a cell past Cells.
    #[must_use]
    pub fn marked(&self, mark: TestMark, cell: u8) -> Option<Self> {
        if cell >= self.cells {
            return None;
        }
        let mut out = self.clone();
        let (this, other) = match mark {
            TestMark::Best => (&mut out.best, &mut out.second),
            TestMark::Second => (&mut out.second, &mut out.best),
        };
        *this = if *this == Some(cell) {
            None
        } else {
            Some(cell)
        };
        if *other == Some(cell) {
            *other = None;
        }
        Some(out)
    }

    /// The pick line under the table ("Best: 40 %, 20 mm/s, 1 ×"), `None` without a Best cell.
    #[must_use]
    pub fn best_line(&self) -> Option<String> {
        let best = self.cell_settings(self.best?);
        Some(format!(
            "Best: {} %, {} mm/s, {} ×",
            best.pressure.get(),
            best.speed.get(),
            best.passes.get()
        ))
    }
}

/// The job operations of the test cut `name` (criterion 61): one Cut with the Drag knife per
/// cell, left to right, each at its own pressure; `cells[i]` are cell `i`'s items.
#[must_use]
pub fn cell_operations(
    name: &str,
    fields: &TestCutFields,
    cells: Vec<Vec<JobItem>>,
) -> Vec<JobOperation> {
    cells
        .into_iter()
        .zip(0..fields.cells)
        .map(|(items, index)| JobOperation {
            name: name.to_owned(),
            kind: OpKind::Cut,
            settings: fields.cell_settings(index),
            options: PathOptions::default(),
            items,
            material: None,
        })
        .collect()
}

/// The width and height of a test cut of `cells` cells, mm.
#[must_use]
pub fn test_cut_size(cells: u8) -> (f64, f64) {
    let n = f64::from(cells.max(1));
    (n.mul_add(CELL_MM, (n - 1.0) * CELL_GAP_MM), CELL_MM)
}

/// The two closed shapes of cell `index` of a test cut whose top-left corner is `origin`: the
/// 10 mm square and the equilateral triangle of 6 mm side centred inside it, apex up (Cricut's
/// test shape, criterion 61).
#[must_use]
pub fn cell_shapes(origin: Point, index: u8) -> [Vec<Point>; 2] {
    let x = f64::from(index).mul_add(CELL_MM + CELL_GAP_MM, origin.x);
    let y = origin.y;
    let square = vec![
        Point::new(x, y),
        Point::new(x + CELL_MM, y),
        Point::new(x + CELL_MM, y + CELL_MM),
        Point::new(x, y + CELL_MM),
    ];
    let (cx, cy) = (x + CELL_MM / 2.0, y + CELL_MM / 2.0);
    let h = TRIANGLE_MM * 3f64.sqrt() / 2.0;
    let triangle = vec![
        Point::new(cx, cy - h / 2.0),
        Point::new(cx + TRIANGLE_MM / 2.0, cy + h / 2.0),
        Point::new(cx - TRIANGLE_MM / 2.0, cy + h / 2.0),
    ];
    [square, triangle]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> TestCutFields {
        let cut = CutterSettings {
            pressure: pct(40),
            speed: SpeedMmS::new(20).unwrap(),
            passes: Passes::ONE,
        };
        TestCutFields::new(cut, "K7Q2M")
    }

    /// Criterion 61: five cells from 20 to 60 % in equal steps; a field edit keeps its range.
    #[test]
    fn c61_cells_step_their_pressure_and_fields_keep_their_ranges() {
        let f = fields();
        let p: Vec<u8> = f.pressures().iter().map(|p| p.get()).collect();
        assert_eq!(p, [20, 30, 40, 50, 60]);
        let max = SpeedMmS::new(800).unwrap();
        assert_eq!(
            f.edit("cells", "11", max),
            Err("Cells is 1 to 10.".to_owned())
        );
        assert_eq!(
            f.edit("speed", "900", max),
            Err("Speed is 1 to 800 mm/s.".to_owned())
        );
        assert!(f.edit("pressure_from", "70", max).is_err());
        let one = f.edit("cells", "1", max).unwrap();
        assert_eq!(one.pressures(), [pct(20)]);
        assert_eq!(test_cut_size(5), (66.0, 10.0));
        let [square, triangle] = cell_shapes(Point::new(0.0, 0.0), 1);
        assert_eq!(square[0], Point::new(14.0, 0.0));
        let side = (triangle[1].x - triangle[2].x).abs();
        assert!((side - TRIANGLE_MM).abs() < 1e-9);
    }

    /// Criteria 62 and 65: the marks, the Best line, and damage read as the defaults.
    #[test]
    fn c62_c65_marks_and_damage() {
        let f = fields().marked(TestMark::Best, 2).unwrap();
        assert_eq!(f.best_line().unwrap(), "Best: 40 %, 20 mm/s, 1 ×");
        let f = f.marked(TestMark::Second, 2).unwrap();
        assert_eq!((f.best, f.second), (None, Some(2)));
        assert!(f.marked(TestMark::Best, 5).is_none());
        let max = SpeedMmS::new(800).unwrap();
        let (read, damaged) = TestCutFields::read(&f.write(), &fields(), max);
        assert_eq!((read, damaged), (f.clone(), 0));
        let mut bad = f.write();
        bad.insert(KEY_CELLS.into(), Value::from(0));
        bad.insert(KEY_FROM.into(), Value::from(70));
        let (read, damaged) = TestCutFields::read(&bad, &fields(), max);
        assert_eq!(damaged, 2);
        assert_eq!((read.cells, read.pressure_from.get()), (5, 20));
    }
}
