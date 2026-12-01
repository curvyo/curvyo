//! The tool slots of a job (`specs/0159-cutting-plotter` criteria 51, 69, `adrs.md` PL18, PL26):
//! the slot and tool of each operation (the Maker 3's clamps from its fixed table, a two-carriage
//! GPGL machine's carriages from the pick), the tools loaded at the start and the tool changes in
//! run order.

use crate::job::CutterJob;
use crate::operation::OpKind;
use crate::operation_options::{PathOptions, ScoreTool};
use crate::picks::{Blade, Carriage};

/// A tool slot: a clamp of the Maker 3 or a carriage of a two-carriage GPGL machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Clamp {
    /// Clamp A: the pen and the scoring stylus.
    A,
    /// Clamp B: every blade, the scoring wheel and the `QuickSwap` tips.
    B,
    /// A carriage of a GPGL machine (criterion 69).
    Carriage(Carriage),
}

impl Clamp {
    /// The clamp of a `CutcutGo` operation of `kind` (criterion 85): Draw and Score in clamp A,
    /// Cut and Perforate in clamp B.
    #[must_use]
    pub const fn cutcutgo(kind: OpKind) -> Self {
        match kind {
            OpKind::Draw | OpKind::Score => Self::A,
            _ => Self::B,
        }
    }

    /// Its words in the play bar's line ("clamp A", "Tool 1").
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::A => "clamp A",
            Self::B => "clamp B",
            Self::Carriage(carriage) => carriage.label(),
        }
    }
}

/// The tool an operation holds in its clamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClampTool {
    /// The pen (Draw).
    Pen,
    /// The scoring stylus.
    ScoringStylus,
    /// The scoring wheel.
    ScoringWheel,
    /// A Cut's blade; Perforate takes the Fine-point blade (Proposal).
    Blade(Blade),
    /// The debossing tip.
    DebossingTip,
    /// The engraving tip.
    EngravingTip,
    /// The wavy blade.
    WavyBlade,
    /// The foil tool, every size (Proposal: a size is the tip the maker fits, no tool change).
    FoilTool,
    /// The blade of an open plotter (GPGL Cut and Perforate, criterion 69).
    OpenBlade,
    /// The scoring tool of an open plotter (GPGL Score).
    ScoringTool,
}

impl ClampTool {
    /// The tool of an operation of `kind` with `options`.
    #[must_use]
    pub const fn of(kind: OpKind, options: &PathOptions) -> Self {
        match kind {
            OpKind::Draw => Self::Pen,
            OpKind::Score => match options.tool {
                ScoreTool::Stylus => Self::ScoringStylus,
                ScoreTool::Wheel => Self::ScoringWheel,
            },
            OpKind::Cut => Self::Blade(options.blade),
            OpKind::Perforate => Self::Blade(Blade::FinePoint),
            OpKind::Deboss => Self::DebossingTip,
            OpKind::EngraveLine => Self::EngravingTip,
            OpKind::Wavy => Self::WavyBlade,
            OpKind::Foil => Self::FoilTool,
        }
    }

    /// The tool of a GPGL operation of `kind`: the pen, the scoring tool or the blade.
    #[must_use]
    pub const fn open(kind: OpKind) -> Self {
        match kind {
            OpKind::Draw => Self::Pen,
            OpKind::Score => Self::ScoringTool,
            _ => Self::OpenBlade,
        }
    }

    /// The Maker 3 clamp it goes in (Cricut's published use, Proposal).
    #[must_use]
    pub const fn clamp(self) -> Clamp {
        match self {
            Self::Pen | Self::ScoringStylus => Clamp::A,
            _ => Clamp::B,
        }
    }

    /// Its name in the play bar's line ("pen", "Fine-point blade").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pen => "pen",
            Self::ScoringStylus => "Scoring stylus",
            Self::ScoringWheel => "Scoring wheel",
            Self::Blade(blade) => blade.tool_name(),
            Self::DebossingTip => "Debossing tip",
            Self::EngravingTip => "Engraving tip",
            Self::WavyBlade => "Wavy blade",
            Self::FoilTool => "Foil tool",
            Self::OpenBlade => "blade",
            Self::ScoringTool => "scoring tool",
        }
    }
}

/// A place where the next operation needs another tool in a clamp that already holds one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolChange {
    /// The index of the operation that needs it, in run order.
    pub op: usize,
    /// The clamp.
    pub clamp: Clamp,
    /// The tool to put in.
    pub tool: ClampTool,
}

impl ToolChange {
    /// The play bar's line while Play stands at it: "Tool change: put the Fine-point blade in
    /// clamp B.", "Tool change: put the pen in Tool 1." (`ux-notes.md` 20.3, 22.3).
    #[must_use]
    pub fn text(&self) -> String {
        format!(
            "Tool change: put the {} in {}.",
            self.tool.label(),
            self.clamp.words()
        )
    }
}

/// The tools of a job: loaded at the start, then changed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ToolPlan {
    /// The first tool of each clamp, clamp A first.
    pub loads: Vec<(Clamp, ClampTool)>,
    /// The changes in run order.
    pub changes: Vec<ToolChange>,
}

impl ToolPlan {
    /// The plan of operations needing a tool in a slot each, in run order.
    #[must_use]
    pub fn of(tools: &[(Clamp, ClampTool)]) -> Self {
        let mut held: Vec<(Clamp, ClampTool)> = Vec::new();
        let mut changes = Vec::new();
        for (op, &(clamp, tool)) in tools.iter().enumerate() {
            match held.iter_mut().find(|(c, _)| *c == clamp) {
                Some(slot) => {
                    if slot.1 != tool {
                        changes.push(ToolChange { op, clamp, tool });
                    }
                    slot.1 = tool;
                }
                None => held.push((clamp, tool)),
            }
        }
        let mut loads: Vec<(Clamp, ClampTool)> = Vec::new();
        for &(clamp, tool) in tools {
            if !loads.iter().any(|(c, _)| *c == clamp) {
                loads.push((clamp, tool));
            }
        }
        loads.sort_by_key(|(clamp, _)| *clamp);
        Self { loads, changes }
    }

    /// The play bar's line before Play: "Load: pen in clamp A, Debossing tip in clamp B.";
    /// `None` for a job that loads nothing.
    #[must_use]
    pub fn load_text(&self) -> Option<String> {
        if self.loads.is_empty() {
            return None;
        }
        let parts: Vec<String> = self
            .loads
            .iter()
            .map(|(clamp, tool)| format!("{} in {}", tool.label(), clamp.words()))
            .collect();
        Some(format!("Load: {}.", parts.join(", ")))
    }
}

impl CutterJob {
    /// The Maker 3 clamps' plan of the job's operations that run something, in run order; a
    /// change's `op` is its index in [`CutterJob::operations`].
    #[must_use]
    pub fn tool_plan(&self) -> ToolPlan {
        self.plan_by(|run| {
            let tool = ClampTool::of(run.kind, &run.options);
            (tool.clamp(), tool)
        })
    }

    /// The clamps' plan of a `CutcutGo` job (criterion 85): Draw and Score in clamp A, Cut and
    /// Perforate in clamp B, the open plotter's tools.
    #[must_use]
    pub fn cutcutgo_plan(&self) -> ToolPlan {
        self.plan_by(|run| (Clamp::cutcutgo(run.kind), ClampTool::open(run.kind)))
    }

    /// The carriages' plan of a two-carriage GPGL job whose Cut defaults to `cut` (criterion 69):
    /// each operation's tool in its picked carriage.
    #[must_use]
    pub fn carriage_plan(&self, cut: Carriage) -> ToolPlan {
        self.plan_by(|run| {
            (
                Clamp::Carriage(run.options.carriage_of(run.kind, cut)),
                ClampTool::open(run.kind),
            )
        })
    }

    /// The plan with each running operation's slot and tool from `slot`.
    fn plan_by(&self, slot: impl Fn(&crate::job::OperationRun) -> (Clamp, ClampTool)) -> ToolPlan {
        let running: Vec<(usize, (Clamp, ClampTool))> = self
            .operations
            .iter()
            .enumerate()
            .filter(|(_, run)| !run.paths.is_empty())
            .map(|(op, run)| (op, slot(run)))
            .collect();
        let tools: Vec<(Clamp, ClampTool)> = running.iter().map(|(_, tool)| *tool).collect();
        let mut plan = ToolPlan::of(&tools);
        for change in &mut plan.changes {
            change.op = running[change.op].0;
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(kinds: &[(OpKind, ScoreTool)]) -> Vec<(Clamp, ClampTool)> {
        kinds
            .iter()
            .map(|&(kind, tool)| {
                let tool = ClampTool::of(
                    kind,
                    &PathOptions {
                        tool,
                        ..PathOptions::default()
                    },
                );
                (tool.clamp(), tool)
            })
            .collect()
    }

    /// Criterion 69: blade in Tool 1 and pen in Tool 2 need no change; a pen picked into Tool 1
    /// after a Cut is one.
    #[test]
    fn c69_two_carriages_load_blade_and_pen_and_change_only_in_one_carriage() {
        let slot = |kind: OpKind, carriage: Option<Carriage>| {
            let options = PathOptions {
                carriage,
                ..PathOptions::default()
            };
            (
                Clamp::Carriage(options.carriage_of(kind, Carriage::Tool1)),
                ClampTool::open(kind),
            )
        };
        let plan = ToolPlan::of(&[slot(OpKind::Draw, None), slot(OpKind::Cut, None)]);
        assert!(plan.changes.is_empty(), "criterion 69");
        assert_eq!(
            plan.load_text().as_deref(),
            Some("Load: blade in Tool 1, pen in Tool 2.")
        );
        let plan = ToolPlan::of(&[
            slot(OpKind::Cut, None),
            slot(OpKind::Draw, Some(Carriage::Tool1)),
        ]);
        let texts: Vec<String> = plan.changes.iter().map(ToolChange::text).collect();
        assert_eq!(texts, ["Tool change: put the pen in Tool 1."]);
    }

    /// Lead decisions 2026-12-01 (Proposal): on the Cameo 5 a Cut defaults to Tool 2,
    /// Perforate follows it and Draw takes Tool 1, so a Cut and a Draw need no tool change.
    #[test]
    fn on_the_cameo_5_cut_and_perforate_take_tool_2_and_draw_tool_1() {
        let cut = crate::SILHOUETTE_CAMEO_5.profile().values.cut_carriage;
        assert_eq!(cut, Carriage::Tool2);
        assert_eq!(
            crate::SILHOUETTE_CAMEO_4.profile().values.cut_carriage,
            Carriage::Tool1
        );
        let carriage = |kind: OpKind| PathOptions::default().carriage_of(kind, cut);
        assert_eq!(carriage(OpKind::Perforate), Carriage::Tool2);
        let slot = |kind: OpKind| (Clamp::Carriage(carriage(kind)), ClampTool::open(kind));
        let plan = ToolPlan::of(&[slot(OpKind::Draw), slot(OpKind::Cut)]);
        assert_eq!(
            plan.load_text().as_deref(),
            Some("Load: pen in Tool 1, blade in Tool 2.")
        );
        assert!(plan.changes.is_empty(), "no tool change");
    }

    #[test]
    fn draw_and_cut_need_no_change_but_four_kinds_need_two() {
        let s = ScoreTool::Stylus;
        let plan = ToolPlan::of(&tools(&[(OpKind::Draw, s), (OpKind::Cut, s)]));
        assert!(plan.changes.is_empty(), "criterion 51");
        assert_eq!(
            plan.load_text().as_deref(),
            Some("Load: pen in clamp A, Fine-point blade in clamp B.")
        );
        let plan = ToolPlan::of(&tools(&[
            (OpKind::Draw, s),
            (OpKind::Score, s),
            (OpKind::Deboss, s),
            (OpKind::Cut, s),
        ]));
        assert_eq!(
            plan.load_text().as_deref(),
            Some("Load: pen in clamp A, Debossing tip in clamp B.")
        );
        let texts: Vec<String> = plan.changes.iter().map(ToolChange::text).collect();
        assert_eq!(
            texts,
            [
                "Tool change: put the Scoring stylus in clamp A.",
                "Tool change: put the Fine-point blade in clamp B."
            ]
        );
        assert_eq!(
            plan.changes.iter().map(|c| c.op).collect::<Vec<_>>(),
            [1, 3]
        );
        assert_eq!(ToolPlan::of(&[]).load_text(), None);
    }
}
