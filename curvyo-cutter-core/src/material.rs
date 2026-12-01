//! A cutter material (`specs/0159-cutting-plotter` criteria 56 to 58, `adrs.md` PL21): one set
//! per tool of the machine it was made on, its thickness, its Design Space setting text and its
//! test history, with the ranges of each value and the tool an operation takes a set of.

use crate::numbers::{Passes, PressurePct, SpeedMmS};
use crate::operation::{Field, OpKind};
use crate::operation_options::{PathOptions, ScoreTool};
use crate::picks::Blade;
use crate::profile::OutputFormat;

/// The longest name and Design Space setting, in characters (criteria 56, 57).
pub const MATERIAL_TEXT_CHARS: usize = 60;

/// The tool a set is for (criterion 58): what an operation uses on its page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MaterialTool {
    /// HPGL: Cut and Perforate.
    DragKnife,
    /// HPGL: Score.
    ScoringTool,
    /// Both: Draw.
    Pen,
    /// Design Space: a Fine-point Cut and Perforate.
    FinePointBlade,
    /// Design Space: a Deep-point Cut.
    DeepPointBlade,
    /// Design Space: a Rotary Cut.
    RotaryBlade,
    /// Design Space: a Knife Cut.
    KnifeBlade,
    /// Design Space: Score with the stylus.
    ScoringStylus,
    /// Design Space: Score with the wheel.
    ScoringWheel,
    /// Design Space: Wavy.
    WavyBlade,
    /// Design Space: Deboss.
    DebossingTip,
    /// Design Space: Engrave.
    EngravingTip,
    /// Design Space: Foil.
    FoilTool,
}

impl MaterialTool {
    /// Every tool, HPGL's three first.
    pub const ALL: [Self; 13] = [
        Self::DragKnife,
        Self::ScoringTool,
        Self::Pen,
        Self::FinePointBlade,
        Self::DeepPointBlade,
        Self::RotaryBlade,
        Self::KnifeBlade,
        Self::ScoringStylus,
        Self::ScoringWheel,
        Self::WavyBlade,
        Self::DebossingTip,
        Self::EngravingTip,
        Self::FoilTool,
    ];

    /// The tools of an HPGL machine, in the "+ Set" list's order (criterion 58).
    pub const HPGL: [Self; 3] = [Self::DragKnife, Self::ScoringTool, Self::Pen];

    /// The stored value.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::DragKnife => "drag_knife",
            Self::ScoringTool => "scoring_tool",
            Self::Pen => "pen",
            Self::FinePointBlade => "fine_point_blade",
            Self::DeepPointBlade => "deep_point_blade",
            Self::RotaryBlade => "rotary_blade",
            Self::KnifeBlade => "knife_blade",
            Self::ScoringStylus => "scoring_stylus",
            Self::ScoringWheel => "scoring_wheel",
            Self::WavyBlade => "wavy_blade",
            Self::DebossingTip => "debossing_tip",
            Self::EngravingTip => "engraving_tip",
            Self::FoilTool => "foil_tool",
        }
    }

    /// The tool a stored value names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.key() == key)
    }

    /// Its word ("Drag knife").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DragKnife => "Drag knife",
            Self::ScoringTool => "Scoring tool",
            Self::Pen => "Pen",
            Self::FinePointBlade => "Fine-point blade",
            Self::DeepPointBlade => "Deep-point blade",
            Self::RotaryBlade => "Rotary blade",
            Self::KnifeBlade => "Knife blade",
            Self::ScoringStylus => "Scoring stylus",
            Self::ScoringWheel => "Scoring wheel",
            Self::WavyBlade => "Wavy blade",
            Self::DebossingTip => "Debossing tip",
            Self::EngravingTip => "Engraving tip",
            Self::FoilTool => "Foil tool",
        }
    }

    /// The kind whose glyph heads its set block (UX 21.1).
    #[must_use]
    pub const fn kind(self) -> OpKind {
        match self {
            Self::ScoringTool | Self::ScoringStylus | Self::ScoringWheel => OpKind::Score,
            Self::Pen => OpKind::Draw,
            Self::WavyBlade => OpKind::Wavy,
            Self::DebossingTip => OpKind::Deboss,
            Self::EngravingTip => OpKind::EngraveLine,
            Self::FoilTool => OpKind::Foil,
            Self::DragKnife
            | Self::FinePointBlade
            | Self::DeepPointBlade
            | Self::RotaryBlade
            | Self::KnifeBlade => OpKind::Cut,
        }
    }
}

/// The tool operation `kind` with `options` uses on a page writing `format` (criterion 58).
#[must_use]
pub fn operation_tool(kind: OpKind, options: &PathOptions, format: OutputFormat) -> MaterialTool {
    // HPGL, GPGL (criterion 68) and DXF: the open plotter's three tools.
    if !format.is_design_space() {
        return match kind {
            OpKind::Score => MaterialTool::ScoringTool,
            OpKind::Draw => MaterialTool::Pen,
            _ => MaterialTool::DragKnife,
        };
    }
    match kind {
        OpKind::Cut => match options.blade {
            Blade::FinePoint => MaterialTool::FinePointBlade,
            Blade::DeepPoint => MaterialTool::DeepPointBlade,
            Blade::Rotary => MaterialTool::RotaryBlade,
            Blade::Knife => MaterialTool::KnifeBlade,
        },
        OpKind::Perforate => MaterialTool::FinePointBlade,
        OpKind::Score => match options.tool {
            ScoreTool::Stylus => MaterialTool::ScoringStylus,
            ScoreTool::Wheel => MaterialTool::ScoringWheel,
        },
        OpKind::Wavy => MaterialTool::WavyBlade,
        OpKind::Deboss => MaterialTool::DebossingTip,
        OpKind::EngraveLine => MaterialTool::EngravingTip,
        OpKind::Foil => MaterialTool::FoilTool,
        OpKind::Draw => MaterialTool::Pen,
    }
}

/// A set's Speed in mm/s: 1 to 10,000 in the record; the page checks it against its machine's
/// Max speed (architect finding 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MaterialSpeed(u16);

impl MaterialSpeed {
    /// The record's bound.
    pub const MAX: u16 = 10_000;

    /// `mm_s` within 1 to 10,000.
    #[must_use]
    pub fn new(mm_s: u64) -> Option<Self> {
        u16::try_from(mm_s)
            .ok()
            .filter(|s| (1..=Self::MAX).contains(s))
            .map(Self)
    }

    /// The value.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// The speed an operation runs on a machine of `max`: clamped to it.
    #[must_use]
    pub fn on_machine(self, max: SpeedMmS) -> SpeedMmS {
        SpeedMmS::new(u64::from(self.0.min(max.get()))).unwrap_or(max)
    }
}

/// A material's Thickness: 0.01 to 10 mm in hundredths (criterion 56).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Thickness(u16);

impl Thickness {
    /// 0.01 mm.
    const MIN: u16 = 1;
    /// 10 mm.
    const MAX: u16 = 1_000;

    /// `mm` rounded to hundredths, `None` off 0.01 to 10 mm.
    #[must_use]
    pub fn from_mm(mm: f64) -> Option<Self> {
        if !mm.is_finite() {
            return None;
        }
        let hundredths = (mm * 100.0).round();
        if !(f64::from(Self::MIN)..=f64::from(Self::MAX)).contains(&hundredths) {
            return None;
        }
        // invariant: checked to lie in 1..=1000 above.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(Self(hundredths as u16))
    }

    /// In mm.
    #[must_use]
    pub fn mm(self) -> f64 {
        f64::from(self.0) / 100.0
    }

    /// Two decimals ("3.00").
    #[must_use]
    pub fn text(self) -> String {
        format!("{:.2}", self.mm())
    }
}

/// Where a set's numbers came from (as `0028` criterion 16).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SetSource {
    /// Typed by the maker.
    Typed,
    /// Saved from the test cut of this id.
    Test(String),
}

impl SetSource {
    /// The line in the set's heading ("Typed", "Test K7Q2M").
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Typed => "Typed".to_owned(),
            Self::Test(id) => format!("Test {id}"),
        }
    }
}

/// One set: the numbers a tool runs with on this material (criterion 57).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CutterSet {
    /// The tool.
    pub tool: MaterialTool,
    /// Pressure.
    pub pressure: PressurePct,
    /// Speed.
    pub speed: MaterialSpeed,
    /// Passes.
    pub passes: Passes,
    /// Where they came from.
    pub source: SetSource,
}

/// One test cut in the record's history (append-only, criterion 62).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CutTest {
    /// The test id.
    pub id: String,
    /// Its cells, left to right.
    pub cells: u8,
    /// The first cell's Pressure.
    pub pressure_from: PressurePct,
    /// The last cell's Pressure.
    pub pressure_to: PressurePct,
    /// Speed.
    pub speed: MaterialSpeed,
    /// Passes.
    pub passes: Passes,
    /// The Best cell's index.
    pub best: Option<u8>,
    /// The Second best cell's index.
    pub second: Option<u8>,
}

/// The machine a material is for: its profile id and name when it was made.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MachineTie {
    /// The profile id.
    pub id: String,
    /// Its name.
    pub name: String,
}

/// A cutter material (criteria 56, 57).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutterMaterial {
    /// The record id.
    pub id: String,
    /// Milliseconds since the Unix epoch of the last change.
    pub modified: i64,
    /// The name, 1 to 60 characters.
    pub name: String,
    /// The machine it was made on.
    pub machine: MachineTie,
    /// The thickness, if given.
    pub thickness: Option<Thickness>,
    /// The Design Space setting, 0 to 60 characters.
    pub design_space_setting: String,
    /// One set per tool at most, in the order they were added.
    pub sets: Vec<CutterSet>,
    /// The tests, append-only.
    pub tests: Vec<CutTest>,
}

impl CutterMaterial {
    /// The set of `tool`.
    #[must_use]
    pub fn set_of(&self, tool: MaterialTool) -> Option<&CutterSet> {
        self.sets.iter().find(|set| set.tool == tool)
    }

    /// Takes `set` as the set of its tool, replacing one there.
    pub fn put_set(&mut self, set: CutterSet) {
        match self.sets.iter_mut().find(|s| s.tool == set.tool) {
            Some(slot) => *slot = set,
            None => self.sets.push(set),
        }
    }

    /// Whether every value holds together: name and setting text, one set per tool.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        material_name(&self.name).is_ok_and(|n| n == self.name)
            && design_space_setting(&self.design_space_setting)
                .is_ok_and(|s| s == self.design_space_setting)
            && self
                .sets
                .iter()
                .enumerate()
                .all(|(i, set)| self.sets[..i].iter().all(|s| s.tool != set.tool))
    }
}

/// The trimmed name, 1 to 60 characters on one line (criterion 56).
///
/// # Errors
/// The field message.
pub fn material_name(text: &str) -> Result<String, String> {
    let name = text.trim();
    let chars = name.chars().count();
    if !(1..=MATERIAL_TEXT_CHARS).contains(&chars) || name.chars().any(char::is_control) {
        return Err("Name is 1 to 60 characters.".to_owned());
    }
    Ok(name.to_owned())
}

/// The trimmed Design Space setting, 0 to 60 characters on one line without control characters
/// (criterion 57, `adrs.md` PL23).
///
/// # Errors
/// The field message.
pub fn design_space_setting(text: &str) -> Result<String, String> {
    let setting = text.trim();
    if setting.chars().count() > MATERIAL_TEXT_CHARS || setting.chars().any(char::is_control) {
        return Err("Design Space setting is at most 60 characters.".to_owned());
    }
    Ok(setting.to_owned())
}

/// The typed Thickness: empty for none, else 0.01 to 10 mm (criterion 56).
///
/// # Errors
/// The field message.
pub fn thickness_of(text: &str) -> Result<Option<Thickness>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<f64>()
        .ok()
        .and_then(Thickness::from_mm)
        .map(Some)
        .ok_or_else(|| "Thickness is 0.01 to 10.00 mm.".to_owned())
}

/// `set` with `field` set to the typed `text` (UX 21.1): Pressure 1 to 100 %, Speed 1 to the
/// machine's `max_speed`, Passes 1 to 10; the source becomes Typed.
///
/// # Errors
/// The field message.
pub fn edit_set(
    set: &CutterSet,
    field: Field,
    text: &str,
    max_speed: SpeedMmS,
) -> Result<CutterSet, String> {
    let n: u64 = text
        .trim()
        .parse()
        .map_err(|_| "Enter a whole number.".to_owned())?;
    let mut out = set.clone();
    match field {
        Field::Pressure => {
            out.pressure =
                PressurePct::new(n).ok_or_else(|| "Pressure is 1 to 100 %.".to_owned())?;
        }
        Field::Speed => {
            out.speed = MaterialSpeed::new(n)
                .filter(|s| s.get() <= max_speed.get())
                .ok_or_else(|| format!("Speed is 1 to {} mm/s.", max_speed.get()))?;
        }
        Field::Passes => {
            out.passes = Passes::new(n).ok_or_else(|| "Passes is 1 to 10.".to_owned())?;
        }
    }
    out.source = SetSource::Typed;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Criterion 58: the tool of each kind on each page; a Rotary Cut on a Maker 3 page takes
    /// the Rotary blade's set.
    #[test]
    fn c58_each_operation_takes_its_tool() {
        let rotary = PathOptions {
            blade: Blade::Rotary,
            ..PathOptions::default()
        };
        let ds = OutputFormat::DesignSpaceSvg;
        let hpgl = OutputFormat::Hpgl;
        assert_eq!(
            operation_tool(OpKind::Cut, &rotary, ds),
            MaterialTool::RotaryBlade
        );
        assert_eq!(
            operation_tool(OpKind::Cut, &rotary, hpgl),
            MaterialTool::DragKnife
        );
        let plain = PathOptions::default();
        for (kind, ds_tool, hpgl_tool) in [
            (
                OpKind::Perforate,
                MaterialTool::FinePointBlade,
                MaterialTool::DragKnife,
            ),
            (
                OpKind::Score,
                MaterialTool::ScoringStylus,
                MaterialTool::ScoringTool,
            ),
            (OpKind::Draw, MaterialTool::Pen, MaterialTool::Pen),
            (
                OpKind::Wavy,
                MaterialTool::WavyBlade,
                MaterialTool::DragKnife,
            ),
            (
                OpKind::Deboss,
                MaterialTool::DebossingTip,
                MaterialTool::DragKnife,
            ),
            (
                OpKind::EngraveLine,
                MaterialTool::EngravingTip,
                MaterialTool::DragKnife,
            ),
            (
                OpKind::Foil,
                MaterialTool::FoilTool,
                MaterialTool::DragKnife,
            ),
        ] {
            assert_eq!(operation_tool(kind, &plain, ds), ds_tool, "{kind:?}");
            assert_eq!(operation_tool(kind, &plain, hpgl), hpgl_tool, "{kind:?}");
        }
        for tool in MaterialTool::ALL {
            assert_eq!(MaterialTool::parse(tool.key()), Some(tool));
        }
    }

    /// Criteria 56 and 57: the ranges and their messages.
    #[test]
    fn c56_c57_values_keep_their_ranges() {
        assert_eq!(material_name("  Vinyl "), Ok("Vinyl".to_owned()));
        assert!(material_name(" ").is_err());
        assert!(material_name(&"x".repeat(61)).is_err());
        assert_eq!(design_space_setting(""), Ok(String::new()));
        assert_eq!(
            design_space_setting(&"x".repeat(61)),
            Err("Design Space setting is at most 60 characters.".to_owned())
        );
        assert!(design_space_setting("a\nb").is_err());
        assert_eq!(thickness_of(""), Ok(None));
        assert_eq!(thickness_of("0.3").unwrap().unwrap().text(), "0.30");
        assert_eq!(
            thickness_of("10.01"),
            Err("Thickness is 0.01 to 10.00 mm.".to_owned())
        );
        assert!(MaterialSpeed::new(10_000).is_some());
        assert!(MaterialSpeed::new(10_001).is_none());
        let max = SpeedMmS::new(800).unwrap();
        assert_eq!(MaterialSpeed::new(900).unwrap().on_machine(max), max);
        let set = CutterSet {
            tool: MaterialTool::DragKnife,
            pressure: PressurePct::new(40).unwrap(),
            speed: MaterialSpeed::new(20).unwrap(),
            passes: Passes::ONE,
            source: SetSource::Test("K7Q2M".to_owned()),
        };
        assert_eq!(
            edit_set(&set, Field::Speed, "900", max),
            Err("Speed is 1 to 800 mm/s.".to_owned())
        );
        let edited = edit_set(&set, Field::Pressure, "50", max).unwrap();
        assert_eq!(edited.pressure.get(), 50);
        assert_eq!(edited.source, SetSource::Typed);
    }
}
