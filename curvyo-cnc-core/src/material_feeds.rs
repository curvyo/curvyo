//! Where an operation's numbers come from (`specs/hhhm-cnc-materials` criterion 16, `adrs.md`
//! MR6): typed on the operation, the tool's own row of the page's material, the CNC material
//! calculated for the cutter, or the tool's own numbers. Pure functions of the tool and the page.

use crate::material::CncMaterial;
use crate::material_calc::{Calculated, MachineLimits, calculate, default_step_down};
use crate::operation::OpKind;
use crate::operation_options::OperationSettings;
use crate::profile::CncValues;
use crate::tool_feeds::DEFAULT_MATERIAL;
use crate::tools::{Tool, ToolKind};
use crate::units::{SafeRange, StepDown};

/// Where a number of an operation comes from (shown on its row).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NumberSource {
    /// Typed on the operation.
    Typed,
    /// The tool's own row for the page's material.
    Tool,
    /// The CNC material, calculated for the tool.
    Material,
    /// The tool's Default numbers.
    Default,
}

impl NumberSource {
    /// The word the operation row shows.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Typed => "Typed",
            Self::Tool => "Tool",
            Self::Material => "Material",
            Self::Default => "Default",
        }
    }
}

/// What a page says about its material: the name the tools' own rows are looked up by, the CNC
/// material attached to it and the page's safe-range position.
#[derive(Debug, Clone, Copy)]
pub struct PageMaterial<'a> {
    /// The page's Material name, `None` for Default.
    pub name: Option<&'a str>,
    /// The CNC material the name stands for, if the page holds one.
    pub material: Option<&'a CncMaterial>,
    /// The safe-range position of the page.
    pub safe_range: SafeRange,
}

/// A tool as an operation runs it on a page, with where its numbers came from.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolNumbers {
    /// The tool with the numbers substituted.
    pub tool: Tool,
    /// Tool, Material or Default; Typed is applied per operation.
    pub source: NumberSource,
    /// What the material calculated, for a Material source.
    pub calc: Option<Calculated>,
}

/// `tool` as it runs on `page` on a machine of `limits` (criterion 16): the tool's own row of
/// the name, else the material's calculation, else the tool's own numbers. Under Material the
/// tool carries spindle speed, feed, plunge and the default step-down of half its diameter; a
/// drill keeps its own feed and step-down (it has none).
#[must_use]
pub fn numbers_for(tool: &Tool, page: &PageMaterial<'_>, limits: &MachineLimits) -> ToolNumbers {
    let plain = |source| ToolNumbers {
        tool: tool.clone(),
        source,
        calc: None,
    };
    if page
        .name
        .is_none_or(|n| n.eq_ignore_ascii_case(DEFAULT_MATERIAL))
    {
        return plain(NumberSource::Default);
    }
    let (own, missing) = tool.for_material(page.name);
    if !missing {
        return ToolNumbers {
            tool: own,
            source: NumberSource::Tool,
            calc: None,
        };
    }
    let Some(calc) = page
        .material
        .and_then(|m| calculate(m, tool, limits, page.safe_range))
    else {
        return plain(NumberSource::Default);
    };
    let mut out = tool.clone();
    out.rpm = calc.rpm;
    out.plunge = calc.plunge;
    if tool.kind != ToolKind::Drill {
        out.feed = calc.feed;
        out.step_down = default_step_down(tool.diameter);
    }
    ToolNumbers {
        tool: out,
        source: NumberSource::Material,
        calc: Some(calc),
    }
}

/// `tool` as operation `s` runs it on `page` and a machine of `values` (criteria 12, 16, 19): the
/// operation's own safe-range position when it has one, the feed limited by Z as well for a
/// V-carve, and under a Material source a V-carve's step-down is its Max depth, one pass up to
/// the longest step-down. A typed spindle speed is applied by the caller over the tool.
#[must_use]
pub fn operation_numbers(
    tool: &Tool,
    page: &PageMaterial<'_>,
    values: &CncValues,
    s: &OperationSettings,
) -> ToolNumbers {
    let on = PageMaterial {
        safe_range: s.safe_range.unwrap_or(page.safe_range),
        ..*page
    };
    let limits = MachineLimits::of(values, s.kind == OpKind::VCarve);
    let mut out = numbers_for(tool, &on, &limits);
    // A Chamfer is cut in one pass too (`bn46` criterion 28): its depth is its Width's.
    if out.source == NumberSource::Material
        && matches!(s.kind, OpKind::VCarve | OpKind::Chamfer)
        && let Some(step) = StepDown::new(s.depth.get().min(StepDown::MAX))
    {
        out.tool.step_down = step;
    }
    // A Pocket pass's typed step-down over the source behind it (criterion 151).
    if let Some(step) = s.step_down {
        out.tool.step_down = step;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material_starters::starter;
    use crate::tool_feeds::FeedRow;
    use crate::units::{FeedMmMin, Rpm, ToolDiameter};

    fn limits() -> MachineLimits {
        MachineLimits {
            spindle_min: Rpm::new(2_000).unwrap(),
            spindle_max: Rpm::new(24_000).unwrap(),
            feed: FeedMmMin::new(50_000.0).unwrap(),
            plunge: FeedMmMin::new(50_000.0).unwrap(),
        }
    }

    fn flat(diameter: f64) -> Tool {
        let mut tool = Tool::new_of(ToolKind::Flat, "t");
        tool.diameter = ToolDiameter::new(diameter).unwrap();
        tool
    }

    /// Criterion 16: Typed (per operation), then the tool's own row, then Material, then Default.
    #[test]
    fn c16_the_order_is_tool_row_then_material_then_default() {
        let mdf = starter("builtin-mdf").unwrap();
        let page = PageMaterial {
            name: Some("MDF / HDF"),
            material: Some(&mdf),
            safe_range: SafeRange::DEFAULT,
        };
        let mut tool = flat(3.175);
        let by_material = numbers_for(&tool, &page, &limits());
        assert_eq!(by_material.source, NumberSource::Material);
        assert_eq!(
            (
                by_material.tool.rpm.get(),
                by_material.tool.feed.get(),
                by_material.tool.plunge.get(),
                by_material.tool.step_down.get()
            ),
            (24_000, 2_943.0, 1_177.0, 1.588)
        );
        let mut own = FeedRow::of_tool(&tool, "mdf / hdf");
        own.feed = FeedMmMin::new(1_200.0).unwrap();
        tool.feeds.push(own);
        let by_tool = numbers_for(&tool, &page, &limits());
        assert_eq!(
            (by_tool.source, by_tool.tool.feed.get()),
            (NumberSource::Tool, 1_200.0)
        );
        tool.feeds.clear();
        let default = PageMaterial { name: None, ..page };
        let plain = numbers_for(&tool, &default, &limits());
        assert_eq!(
            (plain.source, plain.tool.feed.get(), plain.calc),
            (NumberSource::Default, 800.0, None)
        );
    }

    /// Criterion 16, `0161` criterion 64: a name no CNC material stands for, or a machine without
    /// a spindle range, gives Default; a drill keeps its feed and its step-down.
    #[test]
    fn c16_a_tool_row_name_alone_and_a_drill_give_default_or_keep_their_own() {
        let page = PageMaterial {
            name: Some("Plywood"),
            material: None,
            safe_range: SafeRange::DEFAULT,
        };
        assert_eq!(
            numbers_for(&flat(3.175), &page, &limits()).source,
            NumberSource::Default
        );
        let mdf = starter("builtin-mdf").unwrap();
        let page = PageMaterial {
            name: Some("MDF / HDF"),
            material: Some(&mdf),
            safe_range: SafeRange::DEFAULT,
        };
        let none = MachineLimits {
            spindle_max: Rpm::new(0).unwrap(),
            spindle_min: Rpm::new(0).unwrap(),
            ..limits()
        };
        assert_eq!(
            numbers_for(&flat(3.175), &page, &none).source,
            NumberSource::Default
        );
        let drill = Tool::new_of(ToolKind::Drill, "d");
        let n = numbers_for(&drill, &page, &limits());
        assert_eq!(n.source, NumberSource::Material);
        assert_eq!(
            (n.tool.feed, n.tool.step_down),
            (drill.feed, drill.step_down)
        );
        assert_eq!(n.tool.plunge, n.calc.unwrap().plunge);
    }

    /// Criteria 12, 19: an operation's own position drives its numbers; a V-carve cuts its Max
    /// depth in one pass under a Material source, and the Default source keeps the tool's own.
    #[test]
    fn c12_c19_an_operations_own_position_and_a_v_carves_one_pass() {
        let mdf = starter("builtin-mdf").unwrap();
        let page = PageMaterial {
            name: Some("MDF / HDF"),
            material: Some(&mdf),
            safe_range: SafeRange::DEFAULT,
        };
        let mut values = crate::builtins::GENERIC_GRBL_ROUTER.profile().values;
        values.spindle_min = Rpm::new(2_000).unwrap();
        values.spindle_max = Rpm::new(24_000).unwrap();
        values.max_rate = [FeedMmMin::new(50_000.0).unwrap(); 3];
        let tool = flat(6.0);
        let mut s = OperationSettings::new(OpKind::Profile, &tool, 60.0);
        let page_pick = operation_numbers(&tool, &page, &values, &s);
        s.safe_range = SafeRange::new(50);
        let own = operation_numbers(&tool, &page, &values, &s);
        assert_eq!(
            (
                page_pick.tool.rpm.get(),
                page_pick.tool.feed.get(),
                own.tool.rpm.get(),
                own.tool.feed.get()
            ),
            (16_579, 3_730.0, 19_894, 5_371.0)
        );
        assert!(own.tool.rpm.get() > page_pick.tool.rpm.get());
        assert_eq!(own.tool.step_down.get(), 3.0);
        let v = Tool::new_of(ToolKind::VBit, "v");
        let mut carve = OperationSettings::new(OpKind::VCarve, &v, 60.0);
        carve.depth = crate::units::Depth::new(3.0).unwrap();
        let n = operation_numbers(&v, &page, &values, &carve);
        assert_eq!(
            (n.source, n.tool.step_down.get()),
            (NumberSource::Material, 3.0)
        );
        carve.depth = crate::units::Depth::new(40.0).unwrap();
        assert_eq!(
            operation_numbers(&v, &page, &values, &carve)
                .tool
                .step_down
                .get(),
            25.0
        );
        let default = PageMaterial { name: None, ..page };
        assert_eq!(
            operation_numbers(&v, &default, &values, &carve)
                .tool
                .step_down,
            v.step_down,
            "no material: the tool's own step-down"
        );
    }
}
