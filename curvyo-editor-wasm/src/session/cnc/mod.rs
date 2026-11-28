//! The session's CNC pages (`specs/0161-cnc-output` slice 1, ADR 0097): which output page of
//! process `curvyo.cnc` is active, its copy, tools and operations as read, the maker's CNC
//! profiles, the play position and the send in flight. Reading only; the commands live in the
//! submodules.

mod commands;
mod draw;
mod export;
mod job;
mod operations;
#[cfg(test)]
mod tests;
mod view_json;

pub(in crate::session) use view_json::duration;

use curvyo_cnc_core::{
    CncCopy, CncProfile, PROCESS_ID, PROFILE_KIND, RecordError, TOOLS_FIELD, Tool, read_copy,
    read_tools,
};
use curvyo_document_core::{
    FixtureSetRecord, ManufacturingSnapshot, NodeId, OperationSnapshot, Page,
};
use curvyo_laser_core::LibraryWrite;
use curvyo_library_core::RecordMerge;

use super::{Session, Workbench};

/// The CNC record `text` of file `file_name`, its fixture sets read by the laser's reader: the
/// editor glues the two families, since no family crate depends on another (ADR 0097 decision
/// 2, `specs/0161-cnc-output` criterion 22).
pub(in crate::session) fn read_record(
    file_name: &str,
    text: &str,
) -> Result<CncProfile, RecordError> {
    curvyo_cnc_core::read_record(file_name, text, curvyo_laser_core::read_fixture_sets)
}

/// The record text of `profile`, its fixture sets written by the laser's writer.
pub(in crate::session) fn write_record(profile: &CncProfile) -> String {
    curvyo_cnc_core::write_record(profile, curvyo_laser_core::write_fixture_sets)
}

/// [`curvyo_cnc_core::merge_cnc_record`] with the laser's set reader.
pub(in crate::session) fn merge_record(
    id: &str,
    incoming: &str,
    local: Option<&str>,
) -> RecordMerge {
    curvyo_cnc_core::merge_cnc_record(id, incoming, local, curvyo_laser_core::read_fixture_sets)
}

/// The maker's CNC profiles (records of kind `cnc` in `machines/`), the play position and the
/// send in flight (session state).
#[derive(Debug, Default)]
pub(in crate::session) struct CncState {
    /// The user profiles that read, in file order.
    pub(in crate::session) profiles: Vec<CncProfile>,
    /// The play position in seconds of the planner's time; `None` shows the whole job.
    pub(in crate::session) play: Option<f64>,
    /// The token of the next send.
    pub(in crate::session) next_send: u32,
}

impl CncState {
    /// Reads every record of kind `cnc` of the host's `(file name, text)` pairs; another
    /// family's record and a damaged one are skipped.
    pub(in crate::session) fn load(entries: &[(String, String)]) -> Vec<CncProfile> {
        entries
            .iter()
            .filter_map(|(name, text)| read_record(name, text).ok())
            .collect()
    }

    /// The user profile `id`.
    pub(in crate::session) fn find(&self, id: &str) -> Option<&CncProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// Adds or replaces the profile of its id.
    pub(in crate::session) fn put(&mut self, profile: CncProfile) {
        match self.profiles.iter_mut().find(|p| p.id == profile.id) {
            Some(slot) => *slot = profile,
            None => self.profiles.push(profile),
        }
    }

    /// A set edit made on a page (`0161` criterion 22, as the laser's ADR 0060 §5a): the user
    /// profile `id` takes `sets` with a `modified` above its own; `None` for an unknown profile
    /// or unchanged sets.
    pub(in crate::session) fn set_fixture_sets(
        &mut self,
        id: &str,
        sets: Vec<FixtureSetRecord>,
        modified: i64,
    ) -> Option<LibraryWrite> {
        let profile = self.profiles.iter_mut().find(|p| p.id == id)?;
        if profile.fixture_sets == sets {
            return None;
        }
        profile.fixture_sets = sets;
        profile.modified = modified.max(profile.modified.saturating_add(1));
        Some(write_of(profile))
    }

    /// The record text of the user profile `id`.
    pub(in crate::session) fn text(&self, id: &str) -> Option<String> {
        self.find(id).map(write_record)
    }

    /// Writes the record text `text` back as the user profile `id` (undo or redo of a set
    /// edit) with a `modified` above its own; `None` for an unknown profile or a damaged text.
    pub(in crate::session) fn restore(
        &mut self,
        id: &str,
        text: &str,
        modified: i64,
    ) -> Option<LibraryWrite> {
        let mut restored = read_record(&curvyo_laser_core::record_file_name(id), text).ok()?;
        let profile = self.profiles.iter_mut().find(|p| p.id == id)?;
        restored.modified = modified.max(profile.modified.saturating_add(1));
        *profile = restored;
        Some(write_of(profile))
    }
}

/// The library write of `profile`.
fn write_of(profile: &CncProfile) -> LibraryWrite {
    LibraryWrite::Write {
        id: profile.id.clone(),
        text: write_record(profile),
    }
}

/// The active CNC page as read.
pub(in crate::session) struct CncPage {
    /// The manufacturing node.
    pub(in crate::session) id: NodeId,
    /// Its page.
    pub(in crate::session) page: Page,
    /// The profile copy.
    pub(in crate::session) copy: CncCopy,
    /// The tools, never empty.
    pub(in crate::session) tools: Vec<Tool>,
    /// How many stored values of the copy and the tools were damaged.
    pub(in crate::session) damaged: usize,
    /// The operations in list order.
    pub(in crate::session) operations: Vec<OperationSnapshot>,
}

impl CncPage {
    /// Whether `op` is a Profile operation.
    pub(in crate::session) fn is_profile(op: &OperationSnapshot) -> bool {
        op.kind.as_deref() == Some(PROFILE_KIND)
    }

    /// The deepest cut on this machine: its Z travel, in mm.
    pub(in crate::session) fn max_depth_mm(&self) -> f64 {
        self.copy.values.z_travel.as_mm()
    }

    /// The tool `id`, else the first.
    pub(in crate::session) fn tool(&self, id: &str) -> &Tool {
        self.tools
            .iter()
            .find(|t| t.id == id)
            .unwrap_or(&self.tools[0])
    }
}

/// The register key of the tool list.
pub(in crate::session) fn tools_key() -> String {
    format!("x.{PROCESS_ID}.{TOOLS_FIELD}")
}

/// The CNC page of `manufacturing`, `None` for another process or one without its page.
pub(in crate::session) fn cnc_page(manufacturing: &ManufacturingSnapshot) -> Option<CncPage> {
    if manufacturing.process != PROCESS_ID {
        return None;
    }
    let page = manufacturing.page.clone()?;
    let read = read_copy(manufacturing.profile.as_ref());
    let (tools, tools_damaged) = read_tools(
        manufacturing.process_values.get(&tools_key()),
        read.copy.values.spindle_max,
    );
    Some(CncPage {
        id: manufacturing.id,
        page,
        damaged: read.damaged + tools_damaged,
        copy: read.copy,
        tools,
        operations: Vec::new(),
    })
}

impl Session {
    /// The active page when it is a CNC page with its extension on.
    pub(in crate::session) fn active_cnc(&self) -> Option<CncPage> {
        let Workbench::Manufacturing(id) = self.workbench() else {
            return None;
        };
        let manufacturing = self.document.manufacturing(id)?;
        if !self.process_enabled(&manufacturing.process) {
            return None;
        }
        let mut page = cnc_page(&manufacturing)?;
        page.operations = self.document.operations(id).unwrap_or_default();
        Some(page)
    }

    /// The machine name of the CNC page `manufacturing`, for its page row and status.
    pub(in crate::session) fn cnc_machine_name(
        manufacturing: &ManufacturingSnapshot,
    ) -> Option<String> {
        cnc_page(manufacturing).map(|p| p.copy.values.name)
    }
}
