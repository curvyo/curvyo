//! A V-carve's depth limit (`specs/0161-cnc-output` criteria 133 and 134, `adrs.md` CN49,
//! CN50): the bit's cutting length unless "Go deeper than the bit" lifts it to the Z travel.

use crate::operation::OpKind;
use crate::operation_options::OperationSettings;
use crate::tools::Tool;

impl OperationSettings {
    /// The deepest value the depth field takes: the Z travel (`max_depth_mm`), and for a V-carve
    /// without "Go deeper than the bit" at most its V-bit's cutting length (criterion 133). The
    /// limit is a field range, never a read clamp: a stored value above it is kept.
    #[must_use]
    pub fn depth_limit(&self, tools: &[Tool], max_depth_mm: f64) -> f64 {
        if self.kind != OpKind::VCarve || self.go_deeper {
            return max_depth_mm;
        }
        tools
            .iter()
            .find(|t| t.id == self.tool)
            .and_then(Tool::cutting_depth)
            .map_or(max_depth_mm, |cut| cut.min(max_depth_mm))
    }
}
