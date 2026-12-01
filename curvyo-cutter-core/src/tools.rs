//! The tools only some plotters have (`specs/0159-cutting-plotter` criteria 45, 46, 50, `adrs.md`
//! PL17, PL18): their ids in the profile's Tools list, which tool an operation needs, and whether
//! the page's machine lacks it.

use crate::operation::OpKind;
use crate::operation_options::{PathOptions, ScoreTool};
use crate::picks::Blade;
use crate::profile::CutterValues;

/// A tool of the profile's Tools field (criterion 45), in its list order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tool {
    /// The scoring wheel (Score's second tool).
    ScoringWheel,
    /// The debossing tip (Deboss).
    DebossingTip,
    /// The engraving tip (Engrave).
    EngravingTip,
    /// The wavy blade (Wavy).
    WavyBlade,
    /// The foil tool (Foil).
    FoilTool,
    /// The rotary blade (a Cut's Blade).
    RotaryBlade,
    /// The knife blade (a Cut's Blade).
    KnifeBlade,
}

impl Tool {
    /// Every tool, in the Tools field's order (criterion 45).
    pub const ALL: [Self; 7] = [
        Self::ScoringWheel,
        Self::DebossingTip,
        Self::EngravingTip,
        Self::WavyBlade,
        Self::FoilTool,
        Self::RotaryBlade,
        Self::KnifeBlade,
    ];

    /// The stored id in the record's `tools` list (`adrs.md` PL17).
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::ScoringWheel => "scoring_wheel",
            Self::DebossingTip => "debossing_tip",
            Self::EngravingTip => "engraving_tip",
            Self::WavyBlade => "wavy_blade",
            Self::FoilTool => "foil_tool",
            Self::RotaryBlade => "rotary_blade",
            Self::KnifeBlade => "knife_blade",
        }
    }

    /// The tool a stored id names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.key() == key)
    }

    /// Its word in the Machines tab ("Scoring wheel").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ScoringWheel => "Scoring wheel",
            Self::DebossingTip => "Debossing tip",
            Self::EngravingTip => "Engraving tip",
            Self::WavyBlade => "Wavy blade",
            Self::FoilTool => "Foil tool",
            Self::RotaryBlade => "Rotary blade",
            Self::KnifeBlade => "Knife blade",
        }
    }
}

/// A Tools list as stored: the ids in criterion 45's order, each once; `None` for a repeat.
#[must_use]
pub fn sorted_tools(mut tools: Vec<Tool>) -> Option<Vec<Tool>> {
    tools.sort_unstable();
    let before = tools.len();
    tools.dedup();
    (tools.len() == before).then_some(tools)
}

/// The Tools list of a profile record or copy that has none (record format 9 or 10, a copy of
/// format 78 or lower): every tool for Design Space SVG, none for HPGL (`adrs.md` PL17).
#[must_use]
pub fn legacy_tools(values: &CutterValues) -> Vec<Tool> {
    if values.output_format.is_design_space() {
        Tool::ALL.to_vec()
    } else {
        Vec::new()
    }
}

/// The tools the machine offers: its stored list on Design Space SVG, none on HPGL, which keeps
/// the list stored (criterion 45, "offers none").
#[must_use]
pub fn offered(values: &CutterValues) -> &[Tool] {
    if values.output_format.is_design_space() {
        &values.tools
    } else {
        &[]
    }
}

/// The tool an operation of `kind` with `options` needs beyond the basic set (pen, scoring stylus,
/// Fine-point and Deep-point blade), `None` when it needs none.
#[must_use]
pub const fn needed_tool(kind: OpKind, options: &PathOptions) -> Option<Tool> {
    match kind {
        OpKind::Score => match options.tool {
            ScoreTool::Wheel => Some(Tool::ScoringWheel),
            ScoreTool::Stylus => None,
        },
        OpKind::Cut => match options.blade {
            Blade::Rotary => Some(Tool::RotaryBlade),
            Blade::Knife => Some(Tool::KnifeBlade),
            Blade::FinePoint | Blade::DeepPoint => None,
        },
        OpKind::Deboss => Some(Tool::DebossingTip),
        OpKind::EngraveLine => Some(Tool::EngravingTip),
        OpKind::Wavy => Some(Tool::WavyBlade),
        OpKind::Foil => Some(Tool::FoilTool),
        OpKind::Perforate | OpKind::Draw => None,
    }
}

/// The tool the page's machine lacks for an operation (criterion 50), `None` when it runs. On an
/// HPGL page the picks of Cut and Score are kept but unused (`adrs.md` PL14), so only Deboss,
/// Engrave, Wavy and Foil lack theirs there.
#[must_use]
pub fn missing_tool(kind: OpKind, options: &PathOptions, values: &CutterValues) -> Option<Tool> {
    let tool = needed_tool(kind, options)?;
    if !values.output_format.is_design_space() {
        return (!matches!(kind, OpKind::Cut | OpKind::Score)).then_some(tool);
    }
    (!values.tools.contains(&tool)).then_some(tool)
}

/// The warn check of an operation `name` whose machine lacks `tool` (`ux-notes.md` 20.4): "Foil
/// 1: this machine has no foil tool; it is left out."
#[must_use]
pub fn missing_text(name: &str, tool: Tool) -> String {
    format!(
        "{name}: this machine has no {}; it is left out.",
        tool.label().to_lowercase()
    )
}

/// Whether the Select bar offers `kind` on a page of `values` (criterion 46): Cut, Perforate,
/// Score and Draw always (Score not on DXF, criterion 76), the others while the machine offers
/// their tool.
#[must_use]
pub fn kind_offered(kind: OpKind, values: &CutterValues) -> bool {
    let tool = match kind {
        OpKind::Deboss => Tool::DebossingTip,
        OpKind::EngraveLine => Tool::EngravingTip,
        OpKind::Wavy => Tool::WavyBlade,
        OpKind::Foil => Tool::FoilTool,
        OpKind::Score => return values.output_format != crate::profile::OutputFormat::Dxf,
        OpKind::Cut | OpKind::Perforate | OpKind::Draw => return true,
    };
    offered(values).contains(&tool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtins::{CRICUT_MAKER_3, GENERIC_HPGL_CUTTER};
    use crate::profile::OutputFormat;

    #[test]
    fn the_maker_offers_every_kind_and_hpgl_only_the_basic_four() {
        let maker = CRICUT_MAKER_3.profile().values;
        let hpgl = GENERIC_HPGL_CUTTER.profile().values;
        assert_eq!(maker.tools, Tool::ALL, "criterion 45");
        assert_eq!(hpgl.tools, []);
        let offered_kinds = |v: &CutterValues| {
            OpKind::ALL
                .into_iter()
                .filter(|k| kind_offered(*k, v))
                .count()
        };
        assert_eq!(offered_kinds(&maker), 8, "criterion 46");
        assert_eq!(offered_kinds(&hpgl), 4);
        let mut no_foil = maker.clone();
        no_foil.tools.retain(|t| *t != Tool::FoilTool);
        assert_eq!(offered_kinds(&no_foil), 7);
        // A copy switched to HPGL keeps its list but offers none.
        let mut switched = maker;
        switched.output_format = OutputFormat::Hpgl;
        assert!(offered(&switched).is_empty() && switched.tools.len() == 7);
    }

    #[test]
    fn a_missing_tool_leaves_its_operation_out_but_hpgl_keeps_the_picks_unused() {
        let maker = CRICUT_MAKER_3.profile().values;
        let hpgl = GENERIC_HPGL_CUTTER.profile().values;
        let foil = PathOptions::default();
        assert_eq!(missing_tool(OpKind::Foil, &foil, &maker), None);
        assert_eq!(
            missing_tool(OpKind::Foil, &foil, &hpgl),
            Some(Tool::FoilTool),
            "criterion 50"
        );
        let rotary = PathOptions {
            blade: Blade::Rotary,
            ..PathOptions::default()
        };
        assert_eq!(missing_tool(OpKind::Cut, &rotary, &hpgl), None, "PL14");
        let mut no_rotary = maker;
        no_rotary.tools.retain(|t| *t != Tool::RotaryBlade);
        assert_eq!(
            missing_tool(OpKind::Cut, &rotary, &no_rotary),
            Some(Tool::RotaryBlade)
        );
        assert_eq!(
            missing_text("Foil 1", Tool::FoilTool),
            "Foil 1: this machine has no foil tool; it is left out."
        );
        assert_eq!(sorted_tools(vec![Tool::KnifeBlade, Tool::KnifeBlade]), None);
        assert_eq!(
            sorted_tools(vec![Tool::KnifeBlade, Tool::ScoringWheel]),
            Some(vec![Tool::ScoringWheel, Tool::KnifeBlade])
        );
    }
}
