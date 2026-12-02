//! The session's plotter pages (`specs/0159-cutting-plotter` slice 1, ADR 0097): which output page
//! of process `curvyo.cutter` is active, its copy, work area and operations as read, and the maker's
//! cutter profiles. Reading only; the commands live in the submodules.

mod commands;
#[cfg(test)]
mod cutcutgo_tests;
pub(in crate::session) mod draw;
#[cfg(test)]
mod dxf_tests;
pub(in crate::session) mod effect;
mod export;
pub(in crate::session) use export::send_shape;
#[cfg(test)]
mod gpgl_tests;
pub(in crate::session) mod job;
pub(in crate::session) mod material_ops;
#[cfg(test)]
mod material_tests;
mod material_view;
pub(in crate::session) mod materials;
mod operations;
mod play;
#[cfg(test)]
mod send_tests;
pub(in crate::session) mod test_cut;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tools2_tests;
#[cfg(test)]
mod tools_tests;
mod view_json;
mod weeding_row;
#[cfg(test)]
mod weeding_tests;

use curvyo_cutter_core::{CutterCopy, CutterProfile, OpKind, PROCESS_ID, read_copy, read_record};
use curvyo_document_core::{ManufacturingSnapshot, NodeId, OperationSnapshot, Page};

use super::{Session, Workbench};

/// The maker's cutter profiles (records of kind `cutter` in `machines/`, `adrs.md` PL2) and the
/// play position.
#[derive(Debug, Default)]
pub(in crate::session) struct PlotterLibrary {
    /// The user profiles that read, in file order.
    pub(in crate::session) profiles: Vec<CutterProfile>,
    /// The play position on the page's axis (seconds or mm); `None` shows the whole job.
    pub(in crate::session) play: Option<f64>,
    /// The maker's cutter materials in `materials/` (`specs/0159` slice 5).
    pub(in crate::session) materials: materials::CutterMaterialLibrary,
}

impl PlotterLibrary {
    /// Reads every record of kind `cutter` of the host's `(file name, text)` pairs; another
    /// family's record and a damaged one are skipped (the laser reader counts its own).
    pub(in crate::session) fn load(entries: &[(String, String)]) -> Self {
        Self {
            play: None,
            materials: materials::CutterMaterialLibrary::default(),
            profiles: entries
                .iter()
                .filter_map(|(name, text)| read_record(name, text).ok())
                .collect(),
        }
    }

    /// The user profile `id`.
    pub(in crate::session) fn find(&self, id: &str) -> Option<&CutterProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// Adds or replaces the profile of its id.
    pub(in crate::session) fn put(&mut self, profile: CutterProfile) {
        match self.profiles.iter_mut().find(|p| p.id == profile.id) {
            Some(slot) => *slot = profile,
            None => self.profiles.push(profile),
        }
    }
}

/// The active plotter page as read.
pub(in crate::session) struct PlotterPage {
    /// The manufacturing node.
    pub(in crate::session) id: NodeId,
    /// Its page.
    pub(in crate::session) page: Page,
    /// The profile copy.
    pub(in crate::session) copy: CutterCopy,
    /// How many values of the copy were damaged.
    pub(in crate::session) copy_damaged: usize,
    /// The index of the copy's work area the page uses, matched by its stored name and size;
    /// `None` when the machine no longer lists it (lead decision 2026-11-28).
    pub(in crate::session) area: Option<usize>,
    /// The operations in list order.
    pub(in crate::session) operations: Vec<OperationSnapshot>,
    /// The Cuts last switch (UX C12): Draw runs before Cut while it is on.
    pub(in crate::session) cuts_last: bool,
}

impl PlotterPage {
    /// The kind of operation `op`, `None` for a kind the plotter does not know.
    pub(in crate::session) fn kind_of(op: &OperationSnapshot) -> Option<OpKind> {
        op.kind.as_deref().and_then(OpKind::parse)
    }

    /// The kind whose look and chip operation `op` draws with: its own, a test cut's cells the
    /// Cut's (`ux-notes.md` 21.3).
    pub(in crate::session) fn look_kind_of(op: &OperationSnapshot) -> Option<OpKind> {
        Self::kind_of(op).or_else(|| test_cut::is_test_cut(op).then_some(OpKind::Cut))
    }

    /// The machine's area in page mm: the page, which is the chosen work area (ADR 0098
    /// decision 1).
    pub(in crate::session) fn cut_area(&self) -> curvyo_cutter_core::Rect {
        curvyo_cutter_core::Rect::new(
            0.0,
            0.0,
            self.page.size.width.as_mm(),
            self.page.size.height.as_mm(),
        )
    }
}

/// The plotter page of `manufacturing`, `None` for another process or one without its page.
pub(in crate::session) fn plotter_page(
    manufacturing: &ManufacturingSnapshot,
) -> Option<PlotterPage> {
    if manufacturing.process != PROCESS_ID {
        return None;
    }
    let page = manufacturing.page.clone()?;
    let read = read_copy(manufacturing.profile.as_ref());
    let area = super::work_area::chosen_area(manufacturing, &read.copy.values.work_areas);
    Some(PlotterPage {
        id: manufacturing.id,
        page,
        copy: read.copy,
        copy_damaged: read.damaged,
        area,
        operations: Vec::new(),
        cuts_last: cuts_last(manufacturing),
    })
}

/// The plotter page's Cuts last switch, `x.curvyo.cutter.cuts_last` (the format-39 register of
/// every process); on when absent, so a new page runs Draw before Cut (`0159` criterion 9, C12).
pub(in crate::session) fn cuts_last(manufacturing: &ManufacturingSnapshot) -> bool {
    manufacturing
        .process_values
        .get(&format!("x.{PROCESS_ID}.cuts_last"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true)
}

impl Session {
    /// The active page when it is a plotter page with its extension on.
    pub(in crate::session) fn active_plotter(&self) -> Option<PlotterPage> {
        let Workbench::Manufacturing(id) = self.workbench() else {
            return None;
        };
        let manufacturing = self.document.manufacturing(id)?;
        if !self.process_enabled(&manufacturing.process) {
            return None;
        }
        let mut page = plotter_page(&manufacturing)?;
        page.operations = self.document.operations(id).unwrap_or_default();
        Some(page)
    }

    /// The machine name of the plotter page `manufacturing`, for its page row and status.
    pub(in crate::session) fn plotter_machine_name(
        manufacturing: &ManufacturingSnapshot,
    ) -> Option<String> {
        plotter_page(manufacturing).map(|p| p.copy.values.name)
    }
}
