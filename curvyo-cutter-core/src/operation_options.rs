//! The path options of a plotter operation (`specs/0159-cutting-plotter` criteria 32 to 36,
//! `adrs.md` PL13, PL14): Perforate's Cut and Gap length, Blade offset, Overcut and the tool picks
//! as stored in `op_options`, with their ranges and damage read as the default.

use serde_json::{Map, Value};

use crate::cut_depth::CutDepth;
use crate::operation::OpKind;
pub use crate::option_range::{
    BLADE_OFFSET, CUT_LENGTH, GAP_LENGTH, Hundredths, KEY_BLADE_OFFSET, KEY_CUT_LENGTH,
    KEY_GAP_LENGTH, KEY_OVERCUT, OVERCUT, OptionRange,
};
pub use crate::picks::{Blade, Carriage, FoilSize, KEY_BLADE, KEY_CARRIAGE, KEY_SIZE};
use crate::weeding_options::Weeding;

/// The `op_options` key of Score's tool.
pub const KEY_TOOL: &str = "tool";

/// Score's tool on a Design Space page (criterion 32).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ScoreTool {
    /// The scoring stylus, which fits every Cricut (Proposal).
    #[default]
    Stylus,
    /// The scoring wheel.
    Wheel,
}

impl ScoreTool {
    /// The stored value.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Stylus => "stylus",
            Self::Wheel => "wheel",
        }
    }

    /// The tool a stored value names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        [Self::Stylus, Self::Wheel]
            .into_iter()
            .find(|tool| tool.key() == key)
    }

    /// Its name ("Scoring stylus"), in the row and the Design Space group's label (criterion 40).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stylus => "Scoring stylus",
            Self::Wheel => "Scoring wheel",
        }
    }
}

/// Perforate's two lengths, the numbers that shape its dashes (`adrs.md` S4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DashLengths {
    /// The length of each dash before stretching.
    pub cut: Hundredths,
    /// The length of each gap before stretching.
    pub gap: Hundredths,
}

/// The knife's two numbers on an HPGL page (criteria 34, 35).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Knife {
    /// The drag knife's offset behind the holder's axis.
    pub blade_offset: Hundredths,
    /// How far a closed path is cut again past its start.
    pub overcut: Hundredths,
}

impl Knife {
    /// No offset and no overcut: the path stays as it is (criterion 42).
    pub const NONE: Self = Self {
        blade_offset: Hundredths::ZERO,
        overcut: Hundredths::ZERO,
    };
}

/// The path options of one operation; a kind reads and writes only its own (`adrs.md` PL14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PathOptions {
    /// Perforate's dash and gap.
    pub dash: DashLengths,
    /// Cut's and Perforate's knife numbers; Perforate has no overcut.
    pub knife: Knife,
    /// Score's tool.
    pub tool: ScoreTool,
    /// Cut's blade (criterion 48).
    pub blade: Blade,
    /// Foil's size (criterion 47).
    pub size: FoilSize,
    /// The carriage picked on a two-carriage GPGL page; `None` takes the kind's (criterion 69).
    pub carriage: Option<Carriage>,
    /// Cut's and Wavy's weeding (criterion 104).
    pub weeding: Weeding,
    /// Cut's Depth (criterion 108).
    pub depth: CutDepth,
}

impl Default for PathOptions {
    fn default() -> Self {
        Self {
            dash: DashLengths {
                cut: CUT_LENGTH.default,
                gap: GAP_LENGTH.default,
            },
            knife: Knife::NONE,
            tool: ScoreTool::Stylus,
            blade: Blade::FinePoint,
            size: FoilSize::Medium,
            carriage: None,
            weeding: Weeding::default(),
            depth: CutDepth::default(),
        }
    }
}

/// The `op_options` key of `kind`'s tool pick: Score's tool, Cut's blade, Foil's size.
const fn pick_key(kind: OpKind) -> Option<&'static str> {
    match kind {
        OpKind::Score => Some(KEY_TOOL),
        OpKind::Cut => Some(KEY_BLADE),
        OpKind::Foil => Some(KEY_SIZE),
        _ => None,
    }
}

/// The option numbers of `kind`, in their row order.
const fn ranges(kind: OpKind) -> &'static [OptionRange] {
    match kind {
        OpKind::Cut => &[BLADE_OFFSET, OVERCUT],
        OpKind::Perforate => &[CUT_LENGTH, GAP_LENGTH, BLADE_OFFSET],
        OpKind::Score
        | OpKind::Draw
        | OpKind::Wavy
        | OpKind::Deboss
        | OpKind::EngraveLine
        | OpKind::Foil => &[],
    }
}

impl PathOptions {
    /// The carriage the operation of `kind` runs in on a two-carriage page whose Cut defaults to
    /// `cut` ([`crate::CutterValues::cut_carriage`]): the picked one, else `cut` for Cut and
    /// Perforate, the other carriage for Draw, Tool 2 for Score and Tool 1 for the others
    /// (criterion 69; on the Cameo 5, whose Cut is in Tool 2, Draw takes Tool 1).
    #[must_use]
    pub fn carriage_of(self, kind: OpKind, cut: Carriage) -> Carriage {
        let pen = match cut {
            Carriage::Tool1 => Carriage::Tool2,
            Carriage::Tool2 => Carriage::Tool1,
        };
        self.carriage.unwrap_or(match kind {
            OpKind::Draw => pen,
            OpKind::Score => Carriage::Tool2,
            OpKind::Cut | OpKind::Perforate => cut,
            _ => Carriage::Tool1,
        })
    }

    /// The options as the job runs them on a page that `sets_numbers` (Design Space) or not: the
    /// knife numbers are kept in storage there but never applied (criteria 36, 40).
    #[must_use]
    pub const fn for_output(self, sets_numbers: bool) -> Self {
        if sets_numbers {
            Self {
                knife: Knife::NONE,
                ..self
            }
        } else {
            self
        }
    }

    /// Perforate's dash lengths, `None` for another kind (its path runs whole).
    #[must_use]
    pub const fn dashes(self, kind: OpKind) -> Option<DashLengths> {
        match kind {
            OpKind::Perforate => Some(self.dash),
            _ => None,
        }
    }

    /// The knife numbers `kind` applies: Cut both, Perforate the offset only, the others none.
    #[must_use]
    pub const fn knife_of(self, kind: OpKind) -> Knife {
        match kind {
            OpKind::Cut => self.knife,
            OpKind::Perforate => Knife {
                blade_offset: self.knife.blade_offset,
                overcut: Hundredths::ZERO,
            },
            _ => Knife::NONE,
        }
    }

    /// The options with `kind`'s pick set to the stored value `text`, `None` for an unknown one.
    fn picked(self, kind: OpKind, text: &str) -> Option<Self> {
        match kind {
            OpKind::Score => ScoreTool::parse(text).map(|tool| Self { tool, ..self }),
            OpKind::Cut => Blade::parse(text).map(|blade| Self { blade, ..self }),
            OpKind::Foil => FoilSize::parse(text).map(|size| Self { size, ..self }),
            _ => None,
        }
    }

    fn slot(&mut self, key: &str) -> Option<&mut Hundredths> {
        match key {
            KEY_CUT_LENGTH => Some(&mut self.dash.cut),
            KEY_GAP_LENGTH => Some(&mut self.dash.gap),
            KEY_BLADE_OFFSET => Some(&mut self.knife.blade_offset),
            KEY_OVERCUT => Some(&mut self.knife.overcut),
            _ => None,
        }
    }

    /// The number `key`, `None` for a key that is no option number.
    #[must_use]
    pub fn number(self, key: &str) -> Option<Hundredths> {
        let mut copy = self;
        copy.slot(key).map(|n| *n)
    }

    /// The options of `kind` stored in `stored`: a missing key reads as its default; a value out
    /// of range or of the wrong type reads as its default too, counted (`adrs.md` S1).
    #[must_use]
    pub fn read(kind: OpKind, stored: &Map<String, Value>) -> (Self, usize) {
        let mut out = Self::default();
        let mut damaged = 0;
        for range in ranges(kind) {
            let Some(value) = stored.get(range.key) else {
                continue;
            };
            match value
                .as_f64()
                .and_then(Hundredths::of_mm)
                .and_then(|n| range.check(n))
            {
                Some(n) => {
                    if let Some(slot) = out.slot(range.key) {
                        *slot = n;
                    }
                }
                None => damaged += 1,
            }
        }
        if let Some(key) = pick_key(kind)
            && let Some(value) = stored.get(key)
        {
            match value.as_str().and_then(|text| out.picked(kind, text)) {
                Some(picked) => out = picked,
                None => damaged += 1,
            }
        }
        if let Some(value) = stored.get(KEY_CARRIAGE) {
            match value.as_str().and_then(Carriage::parse) {
                Some(carriage) => out.carriage = Some(carriage),
                None => damaged += 1,
            }
        }
        if kind.has_weeding() {
            let (weeding, bad) = Weeding::read(stored);
            out.weeding = weeding;
            damaged += bad;
        }
        if kind == OpKind::Cut {
            let (depth, bad) = CutDepth::read(stored);
            out.depth = depth;
            damaged += bad;
        }
        (out, damaged)
    }

    /// The `op_options` map of `kind`: every key of its kind, always (`adrs.md` S1).
    #[must_use]
    pub fn write(self, kind: OpKind) -> Map<String, Value> {
        let mut map = Map::new();
        for range in ranges(kind) {
            let n = self.number(range.key).unwrap_or(range.default);
            map.insert(range.key.to_owned(), Value::from(n.mm()));
        }
        let pick = match kind {
            OpKind::Score => Some(self.tool.key()),
            OpKind::Cut => Some(self.blade.key()),
            OpKind::Foil => Some(self.size.key()),
            _ => None,
        };
        if let (Some(key), Some(value)) = (pick_key(kind), pick) {
            map.insert(key.to_owned(), Value::from(value));
        }
        // Written only once picked, so a page that never picks one stores what it stored (Proposal).
        if let Some(carriage) = self.carriage {
            map.insert(KEY_CARRIAGE.to_owned(), Value::from(carriage.key()));
        }
        if kind.has_weeding() {
            self.weeding.write_into(&mut map);
        }
        if kind == OpKind::Cut {
            self.depth.write_into(&mut map);
        }
        map
    }

    /// The options with `key` set to the typed `text` (mm, two decimals) or the tool `text`.
    /// `Ok(None)` when `key` is no option of `kind`.
    ///
    /// # Errors
    /// The field message of a value that does not read or is out of its range (`ux-notes.md`
    /// 19.4).
    pub fn edit(self, kind: OpKind, key: &str, text: &str) -> Result<Option<Self>, String> {
        if key == KEY_CARRIAGE {
            return Carriage::parse(text.trim())
                .map(|carriage| {
                    Some(Self {
                        carriage: Some(carriage),
                        ..self
                    })
                })
                .ok_or_else(String::new);
        }
        if kind.has_weeding()
            && let Some(weeding) = self.weeding.edit(key, text)?
        {
            return Ok(Some(Self { weeding, ..self }));
        }
        if kind == OpKind::Cut
            && let Some(depth) = self.depth.edit(key, text)?
        {
            return Ok(Some(Self { depth, ..self }));
        }
        if pick_key(kind) == Some(key) {
            return self
                .picked(kind, text.trim())
                .map(Some)
                .ok_or_else(String::new);
        }
        let Some(range) = ranges(kind).iter().find(|r| r.key == key) else {
            return Ok(None);
        };
        let n = text
            .trim()
            .parse::<f64>()
            .ok()
            .and_then(Hundredths::of_mm)
            .and_then(|n| range.check(n))
            .ok_or_else(|| range.message())?;
        let mut out = self;
        if let Some(slot) = out.slot(key) {
            *slot = n;
        }
        Ok(Some(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_writes_and_reads_back_only_its_own_options() {
        let mut options = PathOptions::default();
        options.knife.blade_offset = Hundredths::new(25);
        let cut = options.write(OpKind::Cut);
        assert_eq!(
            serde_json::to_string(&cut).unwrap(),
            r#"{"blade":"fine_point","blade_offset_mm":0.25,"depth":"kiss","overcut_mm":0.0,"through_pressure_pct":100,"weeding_box":false,"weeding_direction":"both","weeding_gap_mm":1.0,"weeding_lines":false,"weeding_margin_mm":3.0,"weeding_spacing_mm":25.0}"#
        );
        assert_eq!(PathOptions::read(OpKind::Cut, &cut), (options, 0));
        let perforate = PathOptions::default().write(OpKind::Perforate);
        assert_eq!(
            serde_json::to_string(&perforate).unwrap(),
            r#"{"blade_offset_mm":0.0,"cut_length_mm":2.0,"gap_length_mm":1.0}"#
        );
        let score = PathOptions::default().write(OpKind::Score);
        assert_eq!(
            serde_json::to_string(&score).unwrap(),
            r#"{"tool":"stylus"}"#
        );
        assert!(PathOptions::default().write(OpKind::Draw).is_empty());
    }

    #[test]
    fn a_damaged_option_reads_as_its_default_with_a_count() {
        let stored: Map<String, Value> =
            serde_json::from_str(r#"{"cut_length_mm":0,"gap_length_mm":-1,"blade_offset_mm":3}"#)
                .unwrap();
        let (read, damaged) = PathOptions::read(OpKind::Perforate, &stored);
        assert_eq!(damaged, 3, "criterion 43");
        assert_eq!(read, PathOptions::default());
        let stored: Map<String, Value> = serde_json::from_str(r#"{"tool":"laser"}"#).unwrap();
        assert_eq!(PathOptions::read(OpKind::Score, &stored).1, 1);
        // Criterion 54: an unknown Blade and Foil Size read as Fine-point and Medium.
        let stored: Map<String, Value> = serde_json::from_str(r#"{"blade":"laser"}"#).unwrap();
        assert_eq!(
            PathOptions::read(OpKind::Cut, &stored),
            (PathOptions::default(), 1)
        );
        let stored: Map<String, Value> = serde_json::from_str(r#"{"size":"huge"}"#).unwrap();
        let (read, damaged) = PathOptions::read(OpKind::Foil, &stored);
        assert_eq!((read.size, damaged), (FoilSize::Medium, 1));
    }

    /// Criterion 69: the Carriage defaults by kind, is written once picked and reads back; an
    /// unknown one reads as the default with a count.
    #[test]
    fn the_carriage_defaults_by_kind_and_reads_back_once_picked() {
        let options = PathOptions::default();
        assert_eq!(
            options.carriage_of(OpKind::Cut, Carriage::Tool1),
            Carriage::Tool1
        );
        assert_eq!(
            options.carriage_of(OpKind::Perforate, Carriage::Tool1),
            Carriage::Tool1
        );
        assert_eq!(
            options.carriage_of(OpKind::Draw, Carriage::Tool1),
            Carriage::Tool2
        );
        assert_eq!(
            options.carriage_of(OpKind::Score, Carriage::Tool1),
            Carriage::Tool2
        );
        assert!(!options.write(OpKind::Draw).contains_key(KEY_CARRIAGE));
        let picked = options
            .edit(OpKind::Draw, KEY_CARRIAGE, "tool_1")
            .unwrap()
            .unwrap();
        assert_eq!(
            picked.carriage_of(OpKind::Draw, Carriage::Tool1),
            Carriage::Tool1
        );
        let map = picked.write(OpKind::Draw);
        assert_eq!(
            serde_json::to_string(&map).unwrap(),
            r#"{"carriage":"tool_1"}"#
        );
        assert_eq!(PathOptions::read(OpKind::Draw, &map), (picked, 0));
        let stored: Map<String, Value> = serde_json::from_str(r#"{"carriage":"tool_3"}"#).unwrap();
        assert_eq!(PathOptions::read(OpKind::Cut, &stored), (options, 1));
    }

    #[test]
    fn the_blade_and_the_foil_size_write_and_read_back() {
        let options = PathOptions::default()
            .edit(OpKind::Cut, KEY_BLADE, "rotary")
            .unwrap()
            .unwrap();
        assert_eq!(options.blade, Blade::Rotary);
        assert_eq!(
            PathOptions::read(OpKind::Cut, &options.write(OpKind::Cut)),
            (options, 0)
        );
        let foil = PathOptions::default().write(OpKind::Foil);
        assert_eq!(
            serde_json::to_string(&foil).unwrap(),
            r#"{"size":"medium"}"#
        );
        assert!(PathOptions::default().write(OpKind::Deboss).is_empty());
        assert_eq!(
            PathOptions::default().edit(OpKind::Foil, KEY_SIZE, "giant"),
            Err(String::new())
        );
    }

    #[test]
    fn a_typed_option_outside_its_range_is_refused_with_the_range() {
        let options = PathOptions::default();
        assert_eq!(
            options.edit(OpKind::Perforate, KEY_CUT_LENGTH, "0.1"),
            Err("Cut length is 0.20 to 50.00 mm.".to_owned())
        );
        assert_eq!(
            options.edit(OpKind::Cut, KEY_BLADE_OFFSET, "2.5"),
            Err("Blade offset is 0.00 to 2.00 mm.".to_owned())
        );
        assert_eq!(
            options.edit(OpKind::Cut, KEY_OVERCUT, "x"),
            Err("Overcut is 0.00 to 5.00 mm.".to_owned())
        );
        let edited = options
            .edit(OpKind::Perforate, KEY_GAP_LENGTH, "1.256")
            .unwrap()
            .unwrap();
        assert_eq!(edited.dash.gap, Hundredths::new(126), "two decimals");
        assert_eq!(options.edit(OpKind::Perforate, KEY_OVERCUT, "1"), Ok(None));
        assert_eq!(
            options.for_output(true).knife,
            Knife::NONE,
            "Design Space keeps the knife numbers unapplied"
        );
    }
}
