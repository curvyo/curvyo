//! The session's CNC pages (`specs/0161-cnc-output` slices 1 to 3, ADR 0097): which output page of
//! process `curvyo.cnc` is active, its copy, tools and operations as read, the maker's CNC
//! profiles, the play position, the send in flight, the material simulation and its 3D preview panel. Reading only; the commands live in the
//! submodules.

mod arcs;
#[cfg(test)]
mod bn46_tests;
mod canonical_send;
#[cfg(test)]
mod canonical_send_tests;
pub(in crate::session) mod changer;
#[cfg(test)]
mod changer_tests;
mod commands;
pub(super) use commands::add_cnc_page_in;
mod cut_helpers;
mod cut_plan;
#[cfg(test)]
mod cutter_tests;
mod draw;
pub(in crate::session) mod effect;
mod export;
mod flat_effect;
mod flat_view;
mod frame;
pub(in crate::session) mod held_view;
pub(in crate::session) mod job;
mod job_map;
mod job_run;
mod map_tiles;
#[cfg(test)]
mod marks_tests;
pub(in crate::session) mod material;
mod material_commands;
mod material_library;
mod material_markers;
pub(in crate::session) mod material_page;
#[cfg(test)]
mod material_starter_tests;
#[cfg(test)]
mod material_sync_tests;
#[cfg(test)]
mod material_tests;
mod material_view;
#[cfg(test)]
mod operation_outputs_tests;
pub(in crate::session) mod operations;
pub(in crate::session) mod panel;
pub(in crate::session) mod panel_frame;
mod panel_play;
#[cfg(test)]
mod panel_tests;
mod pass_commands;
pub(in crate::session) mod pass_job;
mod pass_view;
pub(in crate::session) mod plan;
mod pocket_view;
#[cfg(test)]
mod program_lines_tests;
pub(in crate::session) mod reference_marks;
#[cfg(test)]
mod s15_tests;
#[cfg(test)]
mod slice10_tests;
#[cfg(test)]
mod slice13_tests;
#[cfg(test)]
mod slice15_tests;
#[cfg(test)]
mod slice3_tests;
#[cfg(test)]
mod slice4_tests;
#[cfg(test)]
mod slice6_tests;
#[cfg(test)]
mod slice7_tests;
#[cfg(test)]
mod slice8_tests;
#[cfg(test)]
mod slice9_tests;
#[cfg(test)]
mod slider_tests;
pub(in crate::session) mod stock;
pub(in crate::session) mod stock_commands;
pub(in crate::session) mod stock_migration;
#[cfg(test)]
mod stock_tests;
#[cfg(test)]
mod t049_tests;
pub(in crate::session) mod tabs;
#[cfg(test)]
mod tests;
pub(in crate::session) mod tool_change;
mod tool_change_pane;
#[cfg(test)]
mod tool_change_tests;
mod tool_commands;
mod tool_library;
#[cfg(test)]
mod tool_library_tests;
mod tool_mesh;
pub(in crate::session) mod tool_order;
pub(in crate::session) mod tool_page;
#[cfg(test)]
mod tool_table_cac8_tests;
mod view_checks;
mod view_json;
mod view_rows;
mod view_text;
pub(in crate::session) mod workholding;
mod workholding_draw;

pub(in crate::session) use material_library::CncMaterialLibrary;
pub(in crate::session) use tool_library::ToolLibrary;
pub(in crate::session) use view_text::{duration, tool_line};

use curvyo_cnc_core::{
    CncCopy, CncMaterial, CncProfile, OpKind, PROCESS_ID, RecordError, Tool, ToolNumbers, read_copy,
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

/// The maker's CNC profiles (records of kind `cnc` in `machines/`), the play position, the send
/// in flight and the material simulation (session state).
#[derive(Debug, Default)]
pub(in crate::session) struct CncState {
    /// The user profiles that read, in file order.
    pub(in crate::session) profiles: Vec<CncProfile>,
    /// The play position in seconds of the planner's time; `None` shows the whole job.
    pub(in crate::session) play: Option<f64>,
    /// The token of the next send.
    pub(in crate::session) next_send: u32,
    /// The maker's tool library (`tools/`, criterion 61).
    pub(in crate::session) tools: ToolLibrary,
    /// The maker's CNC materials (`materials/`, kind `cnc`, `specs/hhhm-cnc-materials`).
    pub(in crate::session) materials: CncMaterialLibrary,
    /// The text of the last job this session sent, for the Paused line (criterion 79).
    pub(in crate::session) sent: Option<String>,
    /// The Material toggles and the height map (slice 9).
    pub(in crate::session) material: material::Material,
    /// The 3D preview panels (`specs/aavx-cnc-3d-preview-panel`).
    pub(in crate::session) panels: panel::Panels,
    /// The CNC pages' stocks, read once per document version (`specs/5mrn-cnc-stock-on-canvas`).
    pub(in crate::session) stock_boards: stock::StockBoards,
    /// The safe Z the maker raised for a change of a page's changer, by page and change index
    /// ("Raise safe Z", `specs/3q0n` S9-C4): session state, the next export writes it.
    pub(in crate::session) raised: std::collections::HashMap<
        NodeId,
        std::collections::BTreeMap<usize, curvyo_cnc_core::MachineZ>,
    >,
    /// The controller's work offset (X and Y, and Z when it reported one) while it is known (`specs/3q0n` S15-C10): fixtures
    /// are in page coordinates, the Z travel's top in machine ones.
    pub(in crate::session) work_offset: Option<([f64; 2], Option<f64>)>,
    /// The last job with its reference spots, kept while the job it was made from and the spots hold.
    pub(in crate::session) marked: reference_marks::MarkedRun,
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
#[derive(Clone, PartialEq)]
pub(in crate::session) struct CncPage {
    /// The manufacturing node.
    pub(in crate::session) id: NodeId,
    /// Its page.
    pub(in crate::session) page: Page,
    /// The profile copy.
    pub(in crate::session) copy: CncCopy,
    /// The tools its operations can name, each with its row of the page's Material: the
    /// built-ins, the library's, then the stored copies (criteria 64, 65); never empty.
    pub(in crate::session) tools: Vec<Tool>,
    /// The tool copies the page stores (`x.curvyo.cnc.tools`).
    pub(in crate::session) copies: Vec<Tool>,
    /// The page's Material, `None` for Default (criterion 64).
    pub(in crate::session) material: Option<String>,
    /// The CNC material the page stores a copy of (`x.curvyo.cnc.material_copy`).
    pub(in crate::session) material_copy: Option<Box<CncMaterial>>,
    /// The CNC material the page runs on: the library's record of the copy's id (live), else
    /// the copy; set where the tools are resolved.
    pub(in crate::session) cnc_material: Option<Box<CncMaterial>>,
    /// Whether the library holds the record of the page's copy (else "Not in your library").
    pub(in crate::session) material_in_library: bool,
    /// The page's safe-range position (`x.curvyo.cnc.safe_range`, criterion 12).
    pub(in crate::session) safe_range: curvyo_cnc_core::SafeRange,
    /// Each of `tools` with where its numbers came from, set where the tools are resolved.
    pub(in crate::session) numbers: Vec<ToolNumbers>,
    /// The page's stock, `None` without one (`specs/5mrn-cnc-stock-on-canvas`); set by
    /// [`Session::active_cnc`], which reads the drawing.
    pub(in crate::session) stock: Option<Box<curvyo_cnc_core::Stock>>,
    /// What the stock's read found beside it (ST1, criterion 10).
    pub(in crate::session) stock_facts: stock::StockFacts,
    /// Group by tool (criterion 73).
    pub(in crate::session) group_by_tool: bool,
    /// The page's Reference marks (`specs/x0k2-continue-job` criterion 39): absent is off.
    pub(in crate::session) reference_marks: curvyo_cnc_core::ReferenceMarks,
    /// The stored Tool order: tool ids of the page (criterion 74).
    pub(in crate::session) tool_order: Vec<String>,
    /// How many stored values of the copy and the tools were damaged.
    pub(in crate::session) damaged: usize,
    /// The operations in list order.
    pub(in crate::session) operations: Vec<OperationSnapshot>,
}

impl CncPage {
    /// Whether `op` is a Profile operation.
    pub(in crate::session) fn is_profile(op: &OperationSnapshot) -> bool {
        Self::kind_of(op) == Some(OpKind::Profile)
    }

    /// The CNC kind of `op`, `None` for a kind CNC does not know.
    pub(in crate::session) fn kind_of(op: &OperationSnapshot) -> Option<OpKind> {
        op.kind.as_deref().and_then(OpKind::parse)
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

    /// The tool `id` with where its numbers came from, else the first's.
    pub(in crate::session) fn numbers_of(&self, id: &str) -> &ToolNumbers {
        let at = self.tools.iter().position(|t| t.id == id).unwrap_or(0);
        &self.numbers[at]
    }
}

/// The CNC page of `manufacturing`, `None` for another process or one without its page.
pub(in crate::session) fn cnc_page(manufacturing: &ManufacturingSnapshot) -> Option<CncPage> {
    if manufacturing.process != PROCESS_ID {
        return None;
    }
    let page = manufacturing.page.clone()?;
    let read = read_copy(manufacturing.profile.as_ref());
    let (copies, tools_damaged) = tool_page::stored_copies(manufacturing);
    let (group_by_tool, group_damaged) = tool_order::page_group(manufacturing);
    let (order, order_damaged) = tool_order::page_tool_order(manufacturing);
    let (material_copy, copy_damaged) = material_page::stored_material_copy(manufacturing);
    let (safe_range, safe_damaged) = material_page::stored_safe_range(manufacturing);
    let (reference_marks, marks_damaged) =
        curvyo_cnc_core::ReferenceMarks::read(manufacturing.process_values.get(&format!(
            "x.{PROCESS_ID}.{}",
            curvyo_cnc_core::REFERENCE_MARKS_FIELD
        )));
    let tools = tool_page::page_tools(&ToolLibrary::default(), &copies);
    let limits = curvyo_cnc_core::MachineLimits::of(&read.copy.values, false);
    let default = curvyo_cnc_core::PageMaterial {
        name: None,
        material: None,
        safe_range,
    };
    let numbers = tools
        .iter()
        .map(|t| curvyo_cnc_core::numbers_for(t, &default, &limits))
        .collect();
    Some(CncPage {
        id: manufacturing.id,
        page,
        stock: None,
        stock_facts: stock::StockFacts::default(),
        damaged: read.damaged
            + tools_damaged
            + group_damaged
            + order_damaged
            + copy_damaged
            + safe_damaged
            + usize::from(marks_damaged),
        group_by_tool,
        reference_marks,
        tool_order: order,
        copy: read.copy,
        tools,
        copies,
        material: tool_page::page_material(manufacturing),
        material_copy,
        cnc_material: None,
        material_in_library: false,
        safe_range,
        numbers,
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
        self.resolve_cnc_tools(&mut page);
        // A Tool order id naming no tool of the page is dropped with the notice (criterion 82).
        let before = page.tool_order.len();
        let tools = &page.tools;
        page.tool_order
            .retain(|id| tools.iter().any(|t| t.id == *id));
        page.damaged += before - page.tool_order.len();
        page.operations = self.document.operations(id).unwrap_or_default();
        if let Some(stock) = self.cnc_page_stock(id) {
            page.damaged += stock.damaged;
            page.stock = stock.stock.map(Box::new);
            page.stock_facts = stock.facts;
        }
        Some(page)
    }

    /// The machine name of the CNC page `manufacturing`, for its page row and status.
    pub(in crate::session) fn cnc_machine_name(
        manufacturing: &ManufacturingSnapshot,
    ) -> Option<String> {
        cnc_page(manufacturing).map(|p| p.copy.values.name)
    }
}
