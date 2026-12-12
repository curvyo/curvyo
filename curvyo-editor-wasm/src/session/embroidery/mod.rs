//! The session's embroidery pages (`specs/0160-embroidery` slice 1, ADR 0097): which output page
//! of process `curvyo.embroidery` is active, its copy, work area, fabric and operations as read,
//! the maker's embroidery profiles and fabrics and the simulation's position. Reading only; the
//! commands live in the submodules.

#[cfg(test)]
mod centre_tests;
pub(in crate::session) mod centres;
pub(in crate::session) mod commands;
pub(in crate::session) mod draw;
pub(in crate::session) mod effect;
mod export;
pub(in crate::session) mod fabric_page;
#[cfg(test)]
mod fabric_tests;
mod fabric_view;
pub(in crate::session) mod fabrics;
#[cfg(test)]
mod fill_tests;
pub(in crate::session) mod import;
#[cfg(target_arch = "wasm32")]
pub use import::EmbroideryImportOutcome;
#[cfg(test)]
mod format_tests;
pub(in crate::session) mod guides;
#[cfg(test)]
mod import_tests;
pub(in crate::session) mod item_sewing;
pub(in crate::session) mod job;
mod lettering_job;
#[cfg(test)]
mod lettering_tests;
mod line3;
#[cfg(test)]
mod line_stitch_tests;
mod marker_drag;
#[cfg(test)]
mod marker_tests;
pub(in crate::session) mod markers;
mod marks_geometry;
mod operations;
#[cfg(test)]
mod pattern_tests;
pub(in crate::session) mod patterns;
#[cfg(test)]
mod satin_column_tests;
pub(in crate::session) mod sewing;
#[cfg(test)]
mod sewing_tests;
mod stitch_text;
#[cfg(test)]
mod tests;
mod view_json;

use curvyo_document_core::{ManufacturingSnapshot, NodeId, OperationSnapshot, Page, Point};
use curvyo_embroidery_core::{
    EmbroideryCopy, EmbroideryProfile, OpKind, PROCESS_ID, read_copy, read_record,
};

use super::{Session, Workbench};

/// The maker's embroidery profiles (records of kind `embroidery` in `machines/`) and the
/// simulation's position (session state, criterion 13).
#[derive(Debug, Default)]
pub(in crate::session) struct EmbroideryState {
    /// The user profiles that read, in file order.
    pub(in crate::session) profiles: Vec<EmbroideryProfile>,
    /// The stitches the Toolpath view shows sewn; `None` shows all.
    pub(in crate::session) play: Option<usize>,
    /// The current Circular centre handle and its drag (criterion 84).
    pub(in crate::session) centre: centres::CentreState,
    /// The current start or end marker and its drag (criteria 107, 108).
    pub(in crate::session) markers: marker_drag::MarkerState,
    /// The maker's fabrics (criteria 94 to 96).
    pub(in crate::session) fabrics: fabrics::FabricLibrary,
}

impl EmbroideryState {
    /// Reads every record of kind `embroidery` of the host's `(file name, text)` pairs; another
    /// family's record and a damaged one are skipped (the laser reader counts its own).
    pub(in crate::session) fn load(entries: &[(String, String)]) -> Vec<EmbroideryProfile> {
        entries
            .iter()
            .filter_map(|(name, text)| read_record(name, text).ok())
            .collect()
    }

    /// The user profile `id`.
    pub(in crate::session) fn find(&self, id: &str) -> Option<&EmbroideryProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// Adds or replaces the profile of its id.
    pub(in crate::session) fn put(&mut self, profile: EmbroideryProfile) {
        match self.profiles.iter_mut().find(|p| p.id == profile.id) {
            Some(slot) => *slot = profile,
            None => self.profiles.push(profile),
        }
    }
}

/// The active embroidery page as read.
pub(in crate::session) struct EmbroideryPage {
    /// The manufacturing node.
    pub(in crate::session) id: NodeId,
    /// Its page.
    pub(in crate::session) page: Page,
    /// The profile copy.
    pub(in crate::session) copy: EmbroideryCopy,
    /// How many values of the copy were damaged.
    pub(in crate::session) copy_damaged: usize,
    /// The index of the copy's work area the page uses, matched by its stored name and size;
    /// `None` when the machine no longer lists it (lead decision 2026-11-28).
    pub(in crate::session) area: Option<usize>,
    /// The operations in list order.
    pub(in crate::session) operations: Vec<OperationSnapshot>,
    /// The page's fabric; `None` for No fabric (criterion 97).
    pub(in crate::session) fabric: Option<fabric_page::ActiveFabric>,
    /// A travel longer than this between blocks of one colour is a trim (criterion 111).
    pub(in crate::session) trim_over: curvyo_embroidery_core::TenthMm,
    /// Whether the stored Trim over was damaged (read as the default, with the notice).
    pub(in crate::session) trim_damaged: usize,
}

impl EmbroideryPage {
    /// The kind of operation `op`, `None` for a kind embroidery does not know.
    pub(in crate::session) fn kind_of(op: &OperationSnapshot) -> Option<OpKind> {
        op.kind.as_deref().and_then(OpKind::parse)
    }

    /// The work-area centre in document mm: the page centre (`adrs.md` EM10).
    pub(in crate::session) fn centre(&self) -> Point {
        Point::new(
            self.page.origin.x + self.page.size.width.as_mm() / 2.0,
            self.page.origin.y + self.page.size.height.as_mm() / 2.0,
        )
    }

    /// The work-area centre in page mm, the frame of the stitch plan's items.
    pub(in crate::session) fn page_centre(&self) -> Point {
        Point::new(
            self.page.size.width.as_mm() / 2.0,
            self.page.size.height.as_mm() / 2.0,
        )
    }
}

/// The embroidery page of `manufacturing`, `None` for another process or one without its page.
pub(in crate::session) fn embroidery_page(
    manufacturing: &ManufacturingSnapshot,
) -> Option<EmbroideryPage> {
    if manufacturing.process != PROCESS_ID {
        return None;
    }
    let page = manufacturing.page.clone()?;
    let read = read_copy(manufacturing.profile.as_ref());
    let area = super::work_area::chosen_area(manufacturing, &read.copy.values.work_areas);
    let (trim_over, trim_damaged) = sewing::read_trim_over(
        manufacturing
            .process_values
            .get(&format!("x.{PROCESS_ID}.{}", sewing::TRIM_OVER_FIELD)),
    );
    Some(EmbroideryPage {
        id: manufacturing.id,
        page,
        copy: read.copy,
        copy_damaged: read.damaged,
        area,
        operations: Vec::new(),
        fabric: None,
        trim_over,
        trim_damaged,
    })
}

impl Session {
    /// The active page when it is an embroidery page with its extension on.
    pub(in crate::session) fn active_embroidery(&self) -> Option<EmbroideryPage> {
        let Workbench::Manufacturing(id) = self.workbench() else {
            return None;
        };
        let manufacturing = self.document.manufacturing(id)?;
        if !self.process_enabled(&manufacturing.process) {
            return None;
        }
        let mut page = embroidery_page(&manufacturing)?;
        page.operations = self.document.operations(id).unwrap_or_default();
        page.fabric = self.active_fabric(&manufacturing);
        Some(page)
    }

    /// The machine name of the embroidery page `manufacturing`, for its page row and status.
    pub(in crate::session) fn embroidery_machine_name(
        manufacturing: &ManufacturingSnapshot,
    ) -> Option<String> {
        embroidery_page(manufacturing).map(|p| p.copy.values.name)
    }
}

/// The Meander Pattern pick's tiles (`specs/0160` criteria 83, 88, `ux-notes.md` 21.5): each id,
/// name and its lines fitted into the 16 px glyph grid (1 to 15, aspect kept), as `[x1, y1, x2,
/// y2]`, drawn from the port's tile data (`adrs.md` EM21).
pub(in crate::session) fn tile_previews() -> serde_json::Value {
    let tiles: Vec<serde_json::Value> = curvyo_embroidery_core::meander_tiles()
        .iter()
        .map(|tile| {
            let lines = tile.preview_lines();
            let (lo, hi) = lines.iter().flat_map(|&(a, b)| [a, b]).fold(
                (
                    kurbo::Point::new(f64::MAX, f64::MAX),
                    kurbo::Point::new(f64::MIN, f64::MIN),
                ),
                |(lo, hi), p| {
                    (
                        kurbo::Point::new(lo.x.min(p.x), lo.y.min(p.y)),
                        kurbo::Point::new(hi.x.max(p.x), hi.y.max(p.y)),
                    )
                },
            );
            let scale = 14.0 / (hi.x - lo.x).max(hi.y - lo.y).max(1e-9);
            let mid = lo.midpoint(hi);
            let at = |p: kurbo::Point| {
                let x = 8.0 + (p.x - mid.x) * scale;
                let y = 8.0 + (p.y - mid.y) * scale;
                [(x * 100.0).round() / 100.0, (y * 100.0).round() / 100.0]
            };
            let lines: Vec<[f64; 4]> = lines
                .iter()
                .filter(|(a, b)| a != b)
                .map(|&(a, b)| {
                    let (p, q) = (at(a), at(b));
                    [p[0], p[1], q[0], q[1]]
                })
                .collect();
            serde_json::json!({ "id": tile.id, "name": tile.name, "lines": lines })
        })
        .collect();
    serde_json::Value::from(tiles)
}
