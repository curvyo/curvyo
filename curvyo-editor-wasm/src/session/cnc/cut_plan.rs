//! The Pocket numbers a cut is cached on, the fields its clearing never reads held fixed
//! (`specs/0161-cnc-output` `adrs.md` CN12, CN20).

use curvyo_cnc_core::{ClearPlan, Tool};

/// The clearing numbers a Pocket's cut is made from (CN20): the fields its clearing never reads
/// stay at fixed values, so an edit of them keeps the cached cut. Rings reads neither the
/// direction nor the other clearings' fields; Adaptive not the Step-over, Spacing, Pattern nor
/// Finish; Plunge not the Engagement.
pub(super) fn cut_plan(s: &curvyo_cnc_core::OperationSettings, tool: &Tool) -> ClearPlan {
    let mut plan = s.pocket.plan(
        tool.diameter,
        s.direction == curvyo_cnc_core::Direction::Climb,
    );
    let fixed = curvyo_cnc_core::PocketOptions::default().plan(tool.diameter, false);
    match plan.clearing {
        curvyo_cnc_core::Clearing::Rings => {
            plan.climb = fixed.climb;
            plan.engagement = fixed.engagement;
            plan.spacing = fixed.spacing;
            plan.pattern = fixed.pattern;
            plan.finish = fixed.finish;
        }
        curvyo_cnc_core::Clearing::Adaptive => {
            plan.step = fixed.step;
            plan.spacing = fixed.spacing;
            plan.pattern = fixed.pattern;
            plan.finish = fixed.finish;
        }
        curvyo_cnc_core::Clearing::Plunge => plan.engagement = fixed.engagement,
    }
    plan
}
