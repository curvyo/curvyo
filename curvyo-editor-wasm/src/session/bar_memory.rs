//! The values the operation bars reopen with (`specs/0172-node-edit-overhaul` criterion 96):
//! written on every field change, read on open, kept after Apply and Cancel, never saved.

use super::path_preview::DEFAULT_SIMPLIFY_MM;
use super::small_paths_preview::DEFAULT_SMALL_MM;
use super::smart_preview::DEFAULT_SMART_PERCENT;
use curvyo_geometry_core::DEFAULT_CORNER_DEGREES;
use curvyo_ui_core::{DEFAULT_CORNER_RADIUS_MM, DIVIDE_PARTS_RANGE};

/// The last values of the bars for the running app.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct BarMemory {
    /// Simplify tolerance, millimetres.
    pub simplify_mm: f64,
    /// Smart simplify amount in percent.
    pub smart_percent: f64,
    /// Smart simplify node count when it was typed (the Nodes mode), else the percent mode.
    pub smart_nodes: Option<usize>,
    /// Smart simplify Keep corners.
    pub smart_keep_corners: bool,
    /// Smart simplify corner angle, degrees.
    pub smart_corner_degrees: f64,
    /// Remove small paths threshold, millimetres.
    pub small_mm: f64,
    /// Insert nodes: the Divide into value, 2 to 20.
    pub divide_parts: usize,
    /// Round corners: the radius (the distance with Chamfer), millimetres.
    pub corner_mm: f64,
    /// Round corners: the Chamfer switch.
    pub corner_chamfer: bool,
}

impl Default for BarMemory {
    fn default() -> Self {
        Self {
            simplify_mm: DEFAULT_SIMPLIFY_MM,
            smart_percent: DEFAULT_SMART_PERCENT,
            smart_nodes: None,
            smart_keep_corners: true,
            smart_corner_degrees: DEFAULT_CORNER_DEGREES,
            small_mm: DEFAULT_SMALL_MM,
            divide_parts: DIVIDE_PARTS_RANGE.0,
            corner_mm: DEFAULT_CORNER_RADIUS_MM,
            corner_chamfer: false,
        }
    }
}
