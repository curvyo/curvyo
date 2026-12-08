//! An arc written as `G1` chords (Generic, criterion 26): the writer's one place that cuts an arc
//! into lines, within the toolpath's own flattening tolerance, so the job keeps its arcs (CN39).

use std::f64::consts::TAU;

use super::Writer;
use crate::profile_toolpath::FLATTEN_TOLERANCE_MM;
use crate::work::WorkPoint;

impl Writer {
    /// `G1` lines from the written position to `to` along the arc around `centre`; the last line
    /// ends exactly on `to`.
    pub(super) fn chords(
        &mut self,
        to: WorkPoint,
        centre: WorkPoint,
        clockwise: bool,
        feed: Option<f64>,
    ) {
        #[allow(clippy::cast_precision_loss)] // exact: micrometres far below 2^53
        let mm = |v: Option<i64>| v.unwrap_or(0) as f64 / 1000.0;
        let from = [mm(self.at[0]), mm(self.at[1]), mm(self.at[2])];
        let (cx, cy) = (centre.x(), centre.y());
        let r = (from[0] - cx).hypot(from[1] - cy);
        let a0 = (from[1] - cy).atan2(from[0] - cx);
        let a1 = (to.y() - cy).atan2(to.x() - cx);
        let mut sweep = if clockwise {
            -(a0 - a1).rem_euclid(TAU)
        } else {
            (a1 - a0).rem_euclid(TAU)
        };
        // A start on the end is a full circle.
        if sweep.abs() < 1e-9 && r > 0.0 {
            sweep = if clockwise { -TAU } else { TAU };
        }
        let step = 2.0 * (1.0 - FLATTEN_TOLERANCE_MM / r.max(FLATTEN_TOLERANCE_MM)).acos();
        // invariant: the count is a small positive whole number
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (sweep.abs() / step.max(1e-6)).ceil().max(1.0) as usize;
        for k in 1..=n {
            #[allow(clippy::cast_precision_loss)]
            let t = k as f64 / n as f64;
            let target = if k == n {
                [to.x(), to.y(), to.z()]
            } else {
                let a = a0 + sweep * t;
                [
                    cx + r * a.cos(),
                    cy + r * a.sin(),
                    from[2] + (to.z() - from[2]) * t,
                ]
            };
            self.motion(false, target.map(Some), feed);
        }
    }
}
