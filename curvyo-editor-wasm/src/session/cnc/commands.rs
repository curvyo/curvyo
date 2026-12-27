//! The commands of a CNC page (`specs/0161-cnc-output` criteria 1 to 4, UX 3 to 5): Add page,
//! Pick and Save as profile and the connector address, each one history step (the connector
//! address is a record edit, not a document step). The tools are the library's
//! (`tool_commands`).

use curvyo_cnc_core::{
    ADD_PAGE_COMMIT_LABEL, BUILTINS, CncCopy, CncProfile, DEFAULT_BUILTIN, PROCESS_ID, WORD,
    builtin, resize_anchor, write_copy,
};
use curvyo_document_core::{NewOutputPage, PageContents, ProfileChange, ProfileSets};
use curvyo_laser_core::{LibraryWrite, new_record_id};

use super::super::Session;
use super::write_record;

/// The step of Pick profile.
const PICK_PROFILE_LABEL: &str = "pick_profile";

/// The page part of Add page for a mill, inside the open batch of `ADD_PAGE_COMMIT_LABEL`:
/// "CNC N" with the copy and work area of `profile`, reference marks on where the dialect sends
/// (`specs/x0k2-continue-job` criterion 39) and the machine's fixture sets. A database pick runs it
/// in the same batch as the new machine (`specs/cac8` MS15).
pub(in crate::session) fn add_cnc_page_in(
    d: &curvyo_document_core::Document,
    profile: &CncProfile,
) -> Option<curvyo_document_core::Page> {
    let copy = write_copy(&CncCopy::of(profile));
    let page = d
        .add_output_page(NewOutputPage {
            process: PROCESS_ID,
            label: WORD,
            profile: Some(&copy),
            work_area: profile.values.work_area,
        })
        .ok()?;
    if let (Some(id), true) = (
        page.kind.manufacturing(),
        profile.values.output_format.can_send(),
    ) {
        d.set_process_register(
            id,
            curvyo_cnc_core::REFERENCE_MARKS_FIELD,
            Some(&serde_json::json!({ "on": true })),
            curvyo_document_core::REFERENCE_MARKS_ON_COMMIT_LABEL,
        )
        .ok()?;
    }
    let sets = &profile.fixture_sets;
    if let (Some(id), false) = (page.kind.manufacturing(), sets.is_empty()) {
        d.set_manufacturing_profile_and_sets(
            id,
            &copy,
            profile.values.work_area,
            resize_anchor(&CncCopy::of(profile)),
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
}

impl Session {
    /// Every CNC profile the pick lists: the built-ins, then the maker's (criterion 2).
    pub(in crate::session) fn cnc_profiles(&self) -> Vec<CncProfile> {
        let mut out: Vec<CncProfile> = BUILTINS
            .iter()
            .filter(|b| !self.manufacturing.machine.hidden.contains(b.id))
            .map(curvyo_cnc_core::Builtin::profile)
            .collect();
        out.extend(self.manufacturing.cnc.profiles.iter().cloned());
        out
    }

    pub(in crate::session) fn cnc_profile(&self, id: &str) -> Option<CncProfile> {
        builtin(id)
            .filter(|_| !self.manufacturing.machine.hidden.contains(id))
            .or_else(|| self.manufacturing.cnc.find(id).cloned())
    }

    /// Add page with CNC (criterion 1): "CNC N" with the copy of `profile` (else the Generic GRBL
    /// router), its page the work area, in one step. Fixtures are the laser's (customer revision
    /// 2026-11-28, criterion 22): the page starts with the machine's fixture sets.
    pub(in crate::session) fn add_cnc_page(&mut self, profile: Option<&str>) -> Option<String> {
        let profile = profile
            .and_then(|id| self.cnc_profile(id))
            .unwrap_or_else(|| DEFAULT_BUILTIN.profile());
        let page = self.recording_unguarded(|this| {
            this.document
                .batch(ADD_PAGE_COMMIT_LABEL, |d| add_cnc_page_in(d, &profile))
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
            shape: curvyo_library_core::MachineShape::default(),
            points: curvyo_library_core::ReferencePoints::default(),
            travel_taken: None,
            tool_table: None,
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
}
