//! A Chamfer's width, its limit and the depth that follows from it
//! (`specs/bn46-cnc-flat-and-round-operations` criterion 27).

use crate::operation::OpKind;
use crate::operation_options::OperationSettings;
use crate::tools::{Tool, ToolKind};
use crate::units::{ChamferWidth, Depth};

/// The width limit of a page without a V-bit, mm.
const NO_BIT_LIMIT_MM: f64 = 1.0;
/// The smallest width, mm.
pub const MIN_WIDTH_MM: f64 = 0.1;

/// The widest face `tool` cuts, mm: (Diameter - Tip) / 2, and what its cutting length reaches.
#[must_use]
pub fn width_limit(tool: Option<&Tool>) -> f64 {
    let Some(t) = tool.filter(|t| t.kind == ToolKind::VBit) else {
        return NO_BIT_LIMIT_MM;
    };
    let by_bit = (t.diameter.get() - t.tip.get()) / 2.0;
    let by_cut = t
        .cutting_depth()
        .map_or(f64::INFINITY, |cut| cut * t.angle.half_tan());
    by_bit.min(by_cut).max(MIN_WIDTH_MM)
}

/// The depth a face of `width` mm needs with `tool`: Width / tan(Angle / 2).
#[must_use]
pub fn depth_for(width: f64, tool: Option<&Tool>) -> f64 {
    tool.filter(|t| t.kind == ToolKind::VBit)
        .map_or(width, |t| width / t.angle.half_tan())
}

impl OperationSettings {
    /// A Chamfer's tool among `tools`.
    fn chamfer_tool<'a>(&self, tools: &'a [Tool]) -> Option<&'a Tool> {
        tools.iter().find(|t| t.id == self.tool)
    }

    /// The widest Width this Chamfer's bit takes.
    #[must_use]
    pub fn chamfer_limit(&self, tools: &[Tool]) -> f64 {
        width_limit(self.chamfer_tool(tools))
    }

    /// The depth the Chamfer's Width needs with its bit, mm.
    #[must_use]
    pub fn chamfer_depth_mm(&self, tools: &[Tool]) -> f64 {
        depth_for(self.flat.width_mm.get(), self.chamfer_tool(tools))
    }

    /// Reads a Chamfer's Width from `options`: within the bit's limit, else the default; how many
    /// values were damaged.
    pub(crate) fn read_width(
        &mut self,
        options: &serde_json::Map<String, serde_json::Value>,
        tools: &[Tool],
    ) -> usize {
        if self.kind != OpKind::Chamfer {
            return 0;
        }
        let limit = self.chamfer_limit(tools);
        let stored = options.get("width_mm");
        let ok = stored
            .and_then(serde_json::Value::as_f64)
            .filter(|w| (MIN_WIDTH_MM - 1e-9..=limit + 1e-9).contains(w))
            .and_then(ChamferWidth::new);
        // invariant: the limit lies within the width's range, `MIN_WIDTH_MM` to 12.5
        self.flat.width_mm = ok
            .or_else(|| ChamferWidth::new(limit.min(1.0)))
            .unwrap_or(self.flat.width_mm);
        self.sync_chamfer(tools, false);
        usize::from(stored.is_some() && ok.is_none())
    }

    /// Sets `depth` from the Width and the bit (a Chamfer has no Depth of its own) and keeps
    /// the Width within the bit's limit when `reset` is set (a new tool, a new page).
    pub(crate) fn sync_chamfer(&mut self, tools: &[Tool], reset: bool) {
        if self.kind != OpKind::Chamfer {
            return;
        }
        let limit = self.chamfer_limit(tools);
        if reset && self.flat.width_mm.get() > limit + 1e-9 {
            self.flat.width_mm = ChamferWidth::new(limit).unwrap_or(self.flat.width_mm);
        }
        let mm = self.chamfer_depth_mm(tools);
        self.depth = Depth::new(mm)
            .or_else(|| Depth::new(Depth::MIN))
            .unwrap_or(self.depth);
    }

    /// The Chamfer with its Width set to `text`.
    ///
    /// # Errors
    /// "Width is 0.1 to <limit> mm." for a number outside the range.
    pub(crate) fn edit_width(&self, text: &str, tools: &[Tool]) -> Result<Self, String> {
        let limit = self.chamfer_limit(tools);
        let width = text
            .parse::<f64>()
            .ok()
            .filter(|w| (MIN_WIDTH_MM - 1e-9..=limit + 1e-9).contains(w))
            .and_then(ChamferWidth::new)
            .ok_or_else(|| {
                // The limit as the bar ends, to the hundredth: "6.35", not a rounded "6.3".
                let text = format!("{limit:.2}");
                let text = text.trim_end_matches('0').trim_end_matches('.');
                format!("Width is 0.1 to {text} mm.")
            })?;
        let mut out = self.clone();
        out.flat.width_mm = width;
        out.sync_chamfer(tools, false);
        Ok(out)
    }
}
