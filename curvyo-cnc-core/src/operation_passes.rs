//! How many passes an operation makes, a Drill's pecks included
//! (`specs/0161-cnc-output` criteria 8, 38, 52).

use crate::operation::OpKind;
use crate::operation_options::OperationSettings;
use crate::tools::Tool;

impl OperationSettings {
    /// The number of passes (Profile, Pocket: ceil(depth / step-down) of `tool`; V-carve at
    /// most ceil(Max depth / step-down)) or pecks (Drill: ceil(depth / peck), 1 for no peck),
    /// counted in whole micrometres so 1.1 / 0.1 is 11 (criteria 8, 38, 52).
    #[must_use]
    pub fn passes(&self, tool: &Tool) -> u32 {
        #[allow(clippy::cast_possible_truncation)] // invariant: a depth in µm, far below i64
        let d = if let Some(unit) = self.unit {
            // A pass's part from its top to its last level (CN58).
            ((unit.bottom_mm - unit.top_mm) * 1_000.0).round() as i64
        } else if self.kind == OpKind::Pocket {
            (self.pocket.floor_mm(self.depth.get()) * 1_000.0).round() as i64
        } else {
            self.depth.um()
        };
        let s = match self.kind {
            OpKind::Drill if self.peck.um() == 0 => d,
            OpKind::Drill => self.peck.um(),
            _ => tool.step_down.um(),
        }
        .max(1);
        u32::try_from((d + s - 1) / s).unwrap_or(u32::MAX).max(1)
    }

    /// A Drill's peck depths in mm, each a whole number of micrometres: the peck, twice the
    /// peck, and so on, the last exactly at the depth (Depth 5, Peck 2: 2, 4, 5).
    #[must_use]
    pub fn peck_depths(&self) -> Vec<f64> {
        let d = self.depth.um();
        let p = self.peck.um();
        if p == 0 || p >= d {
            return vec![self.depth.get()];
        }
        #[allow(clippy::cast_precision_loss)] // invariant: a depth in µm is far below 2^52
        let mut out: Vec<f64> = (1..=d / p)
            .map(|k| k * p)
            .filter(|&z| z < d)
            .map(|z| z as f64 / 1_000.0)
            .collect();
        out.push(self.depth.get());
        out
    }
}
