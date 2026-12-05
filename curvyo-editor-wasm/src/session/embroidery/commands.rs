//! The commands of an embroidery page (`specs/0160-embroidery` criteria 1, 2, UX 3): Add page,
//! Pick and Save as profile, each one history step; the work area is `work_area`'s pick.

use curvyo_document_core::{NewOutputPage, PageKind, ProfileChange};
use curvyo_embroidery_core::{
    ADD_PAGE_COMMIT_LABEL, BUILTINS, DEFAULT_BUILTIN, EmbroideryCopy, EmbroideryProfile,
    PROCESS_ID, WORD, builtin, resize_anchor, write_copy, write_record,
};
use curvyo_laser_core::{LibraryWrite, new_record_id};

use super::super::Session;
use super::super::work_area::{WORK_AREA_FIELD, area_value};

/// The step of Pick profile on an embroidery page.
const PICK_PROFILE_LABEL: &str = "pick_profile";
/// The message of a speed out of range (UX 10).
pub(in crate::session) const SPEED_MESSAGE: &str = "Speed is 100 to 1,500 stitches/min.";

impl Session {
    /// Every embroidery profile the pick lists: the built-ins, then the maker's (criterion 2).
    pub(in crate::session) fn embroidery_profiles(&self) -> Vec<EmbroideryProfile> {
        let mut out: Vec<EmbroideryProfile> = BUILTINS
            .iter()
            .filter(|b| !self.manufacturing.machine.hidden.contains(b.id))
            .map(curvyo_embroidery_core::Builtin::profile)
            .collect();
        out.extend(self.manufacturing.embroidery.profiles.iter().cloned());
        out
    }

    pub(in crate::session) fn embroidery_profile(&self, id: &str) -> Option<EmbroideryProfile> {
        builtin(id)
            .filter(|_| !self.manufacturing.machine.hidden.contains(id))
            .or_else(|| self.manufacturing.embroidery.find(id).cloned())
    }

    /// Add page with Embroidery (criterion 1): "Embroidery N" with the copy of `profile` (else
    /// the W6 EU7), its page the machine's first work area, in one step.
    pub(in crate::session) fn add_embroidery_page(
        &mut self,
        profile: Option<&str>,
    ) -> Option<String> {
        let profile = profile
            .and_then(|id| self.embroidery_profile(id))
            .unwrap_or_else(|| DEFAULT_BUILTIN.profile());
        let copy = write_copy(&EmbroideryCopy::of(&profile));
        let size = profile.values.page_size();
        let page = self.recording_unguarded(|this| {
            this.document.batch(ADD_PAGE_COMMIT_LABEL, |d| {
                let page = d
                    .add_output_page(NewOutputPage {
                        process: PROCESS_ID,
                        label: WORD,
                        profile: Some(&copy),
                        work_area: size,
                    })
                    .ok()?;
                // The choice is stored from the start, so a reorder in the machine keeps it.
                if let (PageKind::Output { manufacturing, .. }, Some(area)) =
                    (&page.kind, profile.values.work_areas.first())
                {
                    let value = area_value(area);
                    d.set_process_register(
                        *manufacturing,
                        WORK_AREA_FIELD,
                        Some(&value),
                        ADD_PAGE_COMMIT_LABEL,
                    )
                    .ok()?;
                }
                Some(page)
            })
        })?;
        self.activate_page(&page.id);
        Some(page.id)
    }

    /// Pick profile on the active embroidery page (criterion 2): the copy of `id` and the page
    /// resized about its centre to the first work area (Reset from profile, the same id, keeps
    /// the page's work area), in one step. `false` for another page, an unknown id or no change.
    pub fn pick_embroidery_profile(&mut self, id: &str) -> bool {
        let (Some(active), Some(profile)) = (self.active_embroidery(), self.embroidery_profile(id))
        else {
            return false;
        };
        let copy = write_copy(&EmbroideryCopy::of(&profile));
        let keep = active.copy.id.as_deref() == Some(id);
        let (area, size) = self.area_after(
            active.id,
            &profile.values.work_areas,
            keep,
            active.page.size,
        );
        self.write_area_step(
            PICK_PROFILE_LABEL,
            ProfileChange::Pick,
            (
                active.id,
                &copy,
                area.as_ref(),
                size,
                resize_anchor(&active.copy),
            ),
        )
    }

    /// Save as profile (criterion 2): the copy becomes a new user record of kind `embroidery`,
    /// synced as a laser profile, and the copy points at it in one step. The new id; `None` on
    /// another page.
    pub fn save_embroidery_profile(&mut self, random: [u8; 16], now_ms: i64) -> Option<String> {
        let active = self.active_embroidery()?;
        let profile = EmbroideryProfile {
            id: new_record_id(random),
            modified: now_ms,
            values: active.copy.values.clone(),
        };
        let text = write_record(&profile);
        let copy = write_copy(&EmbroideryCopy::of(&profile));
        let contents = self.page_contents().unwrap_or_default();
        let id = profile.id.clone();
        self.recording_unguarded(|this| {
            this.document
                .set_manufacturing_profile(
                    active.id,
                    &copy,
                    active.page.size,
                    resize_anchor(&active.copy),
                    ProfileChange::SaveAs,
                    &contents,
                )
                .unwrap_or(false)
        });
        self.manufacturing.embroidery.put(profile);
        self.manufacturing.machine.queue(LibraryWrite::Write {
            id: id.clone(),
            text,
        });
        Some(id)
    }
}
