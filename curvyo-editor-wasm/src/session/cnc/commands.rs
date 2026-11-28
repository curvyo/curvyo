//! The commands of a CNC page (`specs/0161-cnc-output` criteria 1 to 4, UX 3 to 5): Add page,
//! Pick and Save as profile, the connector address and the tool list, each one history step (the
//! connector address is a record edit, not a document step).

use curvyo_cnc_core::{
    ADD_PAGE_COMMIT_LABEL, BUILTINS, CncCopy, CncProfile, DEFAULT_BUILTIN, PROCESS_ID, TOOLS_FIELD,
    Tool, WORD, builtin, resize_anchor, write_copy, write_tools,
};
use curvyo_document_core::{NewOutputPage, NodeId, PageContents, ProfileChange, ProfileSets};
use curvyo_laser_core::{LibraryWrite, new_record_id};

use super::super::Session;
use super::{CncPage, write_record};

/// The step of + Tool.
pub(in crate::session) const ADD_TOOL_LABEL: &str = "add_tool";
/// The step of a tool field.
pub(in crate::session) const EDIT_TOOL_LABEL: &str = "edit_tool";
/// The step of a tool's delete.
pub(in crate::session) const REMOVE_TOOL_LABEL: &str = "remove_tool";
/// The step of Pick profile.
const PICK_PROFILE_LABEL: &str = "pick_profile";

impl Session {
    /// Every CNC profile the pick lists: the built-ins, then the maker's (criterion 2).
    pub(in crate::session) fn cnc_profiles(&self) -> Vec<CncProfile> {
        let mut out: Vec<CncProfile> = BUILTINS
            .iter()
            .map(curvyo_cnc_core::Builtin::profile)
            .collect();
        out.extend(self.manufacturing.cnc.profiles.iter().cloned());
        out
    }

    pub(in crate::session) fn cnc_profile(&self, id: &str) -> Option<CncProfile> {
        builtin(id).or_else(|| self.manufacturing.cnc.find(id).cloned())
    }

    /// Add page with CNC (criterion 1): "CNC N" with the copy of `profile` (else the Generic GRBL
    /// router), its page the work area, in one step. Fixtures are the laser's (customer revision
    /// 2026-11-28, criterion 22): the page starts with the machine's fixture sets.
    pub(in crate::session) fn add_cnc_page(&mut self, profile: Option<&str>) -> Option<String> {
        let profile = profile
            .and_then(|id| self.cnc_profile(id))
            .unwrap_or_else(|| DEFAULT_BUILTIN.profile());
        let copy = write_copy(&CncCopy::of(&profile));
        let page = self.recording_unguarded(|this| {
            this.document.batch(ADD_PAGE_COMMIT_LABEL, |d| {
                let page = d
                    .add_output_page(NewOutputPage {
                        process: PROCESS_ID,
                        label: WORD,
                        profile: Some(&copy),
                        work_area: profile.values.work_area,
                    })
                    .ok()?;
                let sets = &profile.fixture_sets;
                if let (Some(id), false) = (page.kind.manufacturing(), sets.is_empty()) {
                    d.set_manufacturing_profile_and_sets(
                        id,
                        &copy,
                        profile.values.work_area,
                        resize_anchor(&CncCopy::of(&profile)),
                        ProfileChange::Pick,
                        ProfileSets {
                            sets,
                            modified: profile.modified,
                        },
                        // A page that has just been added owns no objects to carry.
                        &PageContents::new(),
                    )
                    .ok()?;
                }
                Some(page)
            })
        })?;
        self.activate_page(&page.id);
        Some(page.id)
    }

    /// Pick profile on the active CNC page (criteria 2, 22): the copy of `id`, the page its work
    /// area and the page's set mirror a fresh mirror of the machine's sets (a built-in: none),
    /// as a laser pick, in one step. `false` for another page, an unknown id or no change.
    pub fn pick_cnc_profile(&mut self, id: &str) -> bool {
        let (Some(active), Some(profile)) = (self.active_cnc(), self.cnc_profile(id)) else {
            return false;
        };
        let map = write_copy(&CncCopy::of(&profile));
        let contents = self.page_contents().unwrap_or_default();
        self.recording_unguarded(|this| {
            this.document.batch(PICK_PROFILE_LABEL, |d| {
                d.set_manufacturing_profile_and_sets(
                    active.id,
                    &map,
                    profile.values.work_area,
                    resize_anchor(&active.copy),
                    ProfileChange::Pick,
                    ProfileSets {
                        sets: &profile.fixture_sets,
                        modified: profile.modified,
                    },
                    &contents,
                )
                .unwrap_or(false)
            })
        })
    }

    /// Save as profile (criterion 2): the copy becomes a new user record of kind `cnc`, synced as
    /// a laser profile, and the copy points at it in one step. The new id.
    pub fn save_cnc_profile(&mut self, random: [u8; 16], now_ms: i64) -> Option<String> {
        let active = self.active_cnc()?;
        let mut profile = CncProfile {
            id: new_record_id(random),
            modified: now_ms,
            values: active.copy.values.clone(),
            fixture_sets: Vec::new(),
        };
        let id = profile.id.clone();
        let contents = self.page_contents().unwrap_or_default();
        let map = write_copy(&CncCopy::of(&profile));
        let pointed = self.recording_unguarded(|this| {
            this.document
                .set_manufacturing_profile(
                    active.id,
                    &map,
                    active.page.size,
                    resize_anchor(&active.copy),
                    ProfileChange::SaveAs,
                    &contents,
                )
                .unwrap_or(false)
        });
        // The page's set mirror goes into the new record with its profile ids, as a laser Save
        // as (ADR 0060 §6 amended), in the same step.
        profile.fixture_sets = self.save_set_mirror(active.id, now_ms, pointed);
        let text = write_record(&profile);
        self.manufacturing.cnc.put(profile);
        self.manufacturing.machine.queue(LibraryWrite::Write {
            id: id.clone(),
            text,
        });
        Some(id)
    }

    /// The user profile record the active CNC page's copy came from.
    pub(in crate::session) fn cnc_record(&self) -> Option<CncProfile> {
        let id = self.active_cnc()?.copy.id?;
        self.manufacturing.cnc.find(&id).cloned()
    }

    fn write_cnc_tools(&mut self, active: &CncPage, tools: &[Tool], label: &str) -> bool {
        let value = write_tools(tools);
        self.recording_unguarded(|this| {
            this.document
                .set_process_register(active.id, TOOLS_FIELD, Some(&value), label)
                .unwrap_or(false)
        })
    }

    /// The + Tool button (criterion 4, UX 5): a flat 3.175 mm end mill with the defaults, its id from
    /// `random`, one step "Add tool". The new id.
    pub fn add_cnc_tool(&mut self, random: [u8; 16]) -> Option<String> {
        let active = self.active_cnc()?;
        let tool = Tool::default_with_id(&new_record_id(random));
        let id = tool.id.clone();
        let mut tools = active.tools.clone();
        tools.push(tool);
        self.write_cnc_tools(&active, &tools, ADD_TOOL_LABEL)
            .then_some(id)
    }

    /// A tool field (criterion 4): one step "Edit tool".
    ///
    /// # Errors
    /// The field message for a value out of its range.
    pub fn edit_cnc_tool(&mut self, id: &str, field: &str, text: &str) -> Result<bool, String> {
        let active = self.active_cnc().ok_or_else(String::new)?;
        let mut tools = active.tools.clone();
        let slot = tools
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(String::new)?;
        *slot = slot.edit(field, text, active.copy.values.spindle_max)?;
        Ok(self.write_cnc_tools(&active, &tools, EDIT_TOOL_LABEL))
    }

    /// Deletes tool `id` (UX 5, N3): the operations that used it move to the first remaining
    /// tool, one step "Remove tool"; the last tool stays.
    pub fn remove_cnc_tool(&mut self, id: &str) -> bool {
        let Some(active) = self.active_cnc() else {
            return false;
        };
        if active.tools.len() < 2 || !active.tools.iter().any(|t| t.id == id) {
            return false;
        }
        let tools: Vec<Tool> = active
            .tools
            .iter()
            .filter(|t| t.id != id)
            .cloned()
            .collect();
        let first = tools[0].id.clone();
        let moved: Vec<(NodeId, serde_json::Map<String, serde_json::Value>)> = active
            .operations
            .iter()
            .filter(|op| CncPage::is_profile(op))
            .filter_map(|op| {
                let (mut s, _) = active.settings_of(op);
                (s.tool == id).then(|| {
                    s.tool.clone_from(&first);
                    (op.id, s.options())
                })
            })
            .collect();
        let value = write_tools(&tools);
        self.recording_unguarded(|this| {
            this.document.batch(REMOVE_TOOL_LABEL, |d| {
                for (op, options) in &moved {
                    let _ = d.write_operation_options(*op, options);
                }
                d.set_process_register(active.id, TOOLS_FIELD, Some(&value), REMOVE_TOOL_LABEL)
                    .unwrap_or(false)
            })
        })
    }
}
