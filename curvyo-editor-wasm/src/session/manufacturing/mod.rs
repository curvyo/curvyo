//! The session's laser pages (ADR 0032 §1, §2 as amended by ADR 0042): which manufacturing the
//! active page holds, which processes are available, the extension switches and the selected
//! placement. All of it is session view state; nothing here writes the document.

mod commands;
pub(super) mod frame;
mod machine;
pub(in crate::session) use machine::ActiveCopy;
mod machine_view;
mod placed_drag;
#[cfg(test)]
mod tests;
mod view_json;

use std::cell::RefCell;
use std::sync::Arc;

use curvyo_document_core::{DocumentVersion, ManufacturingSnapshot, NodeId};
use curvyo_ui_core::ExtensionSettings;

use super::{Session, Workbench};

pub(super) use commands::add_laser_page_in;
pub(super) use machine::saved_jobs;
pub(super) use placed_drag::{NOT_GROUPED_NOTICE, OFF_PAGE_NOTICE};

/// The active output page, the document version and the snapshot read there (`None` when gone).
type HeldPage = (NodeId, DocumentVersion, Option<Arc<ManufacturingSnapshot>>);

/// What the session keeps for laser pages.
#[derive(Debug, Default)]
pub(super) struct ManufacturingState {
    /// The extensions the maker switched off (`extensions.toml`), per user.
    pub(super) extensions: ExtensionSettings,
    /// The members of each placement for the drawing read they were computed from.
    pub(super) placed: frame::PlacedCache,
    /// The maker's machine profiles and the last pick (`specs/0026-machine-profile`).
    pub(super) machine: machine::MachineState,
    /// The maker's cutter profiles (`specs/0159-cutting-plotter` criterion 2).
    pub(super) plotter: super::plotter::PlotterLibrary,
    /// The maker's embroidery profiles and the simulation's position (`specs/0160-embroidery`).
    pub(super) embroidery: super::embroidery::EmbroideryState,
    /// The maker's CNC profiles, the play position and the sends (`specs/0161-cnc-output`).
    pub(super) cnc: super::cnc::CncState,
    /// The Operations view effects of plotter and embroidery items (`0159` `adrs.md` OV3).
    pub(super) effects: super::operations::family_look::FamilyEffects,
    /// The active output page's snapshot for the document version it was read at.
    page_snapshot: RefCell<Option<HeldPage>>,
}

impl Session {
    /// The manufacturing of the active laser page, `None` on another page, on an output page of
    /// another machine family (ADR 0097: the laser's tools leave those pages) or when it is gone.
    pub(in crate::session) fn active_manufacturing(&self) -> Option<Arc<ManufacturingSnapshot>> {
        self.active_output_page()
            .filter(|m| m.process == curvyo_laser_core::PROCESS_ID)
    }

    /// The manufacturing of the active output page of any process, `None` on another page. Read
    /// from the document once per document version: the fixtures, sets and profile copy of a
    /// page with 50 fixture jobs cost 0.3 ms a read, and a view asks for it dozens of times.
    pub(in crate::session) fn active_output_page(&self) -> Option<Arc<ManufacturingSnapshot>> {
        let Workbench::Manufacturing(id) = self.workbench() else {
            return None;
        };
        let version = self.document.version();
        let mut held = self.manufacturing.page_snapshot.borrow_mut();
        if let Some((held_id, held_version, snapshot)) = held.as_ref()
            && *held_id == id
            && *held_version == version
        {
            return snapshot.clone();
        }
        let snapshot = self.document.manufacturing(id).map(Arc::new);
        *held = Some((id, version, snapshot.clone()));
        snapshot
    }

    /// Whether the extension of `process` is compiled in and switched on.
    #[must_use]
    pub fn process_enabled(&self, process: &str) -> bool {
        curvyo_ui_core::manifest(process).is_some_and(|manifest| manifest.workbench().is_some())
            && self.manufacturing.extensions.is_enabled(process)
    }

    /// Whether the manufacturing `id` exists and its extension is on.
    #[must_use]
    pub fn manufacturing_available(&self, id: NodeId) -> bool {
        self.document
            .manufacturing(id)
            .is_some_and(|m| self.process_enabled(&m.process))
    }

    /// Switches the extension `id` on or off (`0093` criterion 11; not an undo step). An active
    /// laser page of a process switched off shows the vector tools and the notice. Returns the
    /// settings file's new text for the host to keep.
    pub fn set_extension_enabled(&mut self, id: &str, enabled: bool) -> String {
        self.manufacturing.extensions.set_enabled(id, enabled);
        self.sync_workbench();
        self.manufacturing.extensions.to_text()
    }

    /// Reads the per-user settings file `extensions.toml` the host kept (ADR 0034 §6).
    pub fn load_extension_settings(&mut self, text: &str) {
        self.manufacturing.extensions = ExtensionSettings::parse(text);
        self.sync_workbench();
    }

    /// The first selected placed page: placed pages are objects of the one selection
    /// (`specs/0100` criterion 17).
    #[must_use]
    pub fn selected_placement(&self) -> Option<NodeId> {
        let placed = self.placement_ids();
        if placed.is_empty() {
            return None;
        }
        self.selection
            .ids()
            .iter()
            .copied()
            .find(|id| placed.contains(id))
    }

    /// The ids of every placed page, read once.
    pub(super) fn placement_ids(&self) -> std::collections::HashSet<NodeId> {
        self.document.placed_pages().iter().map(|p| p.id).collect()
    }
}
