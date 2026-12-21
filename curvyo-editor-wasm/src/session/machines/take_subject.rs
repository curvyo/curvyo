//! The machine a take works on: a page's copy with its size, or the maker's record.

use curvyo_cnc_core::{CncCopy, CncProfile, CncValues};
use curvyo_document_core::{DocumentSize, NodeId};
use curvyo_laser_core::{MachineProfile, ProfileCopy};

use super::super::Session;
use super::Family;

/// A laser page or record as the take sees it.
pub(super) struct LaserSubject {
    /// The profile the take works on: the page's copy and size, or the record itself.
    pub(super) profile: MachineProfile,
    /// The page copy, for a page.
    pub(super) copy: Option<(NodeId, ProfileCopy)>,
    /// The user record the copy came from, for a page, or the record itself.
    pub(super) record: Option<MachineProfile>,
}

/// A mill page or record as the take sees it.
pub(super) struct CncSubject {
    pub(super) values: CncValues,
    pub(super) taken: Option<DocumentSize>,
    pub(super) copy: Option<(NodeId, CncCopy)>,
    pub(super) record: Option<CncProfile>,
}

pub(super) enum Subject {
    Laser(LaserSubject),
    Cnc(CncSubject),
}

impl Session {
    /// The page's machine, or the maker's record `id` when it is not empty.
    pub(super) fn take_subject(&self, id: &str) -> Option<Subject> {
        if id.is_empty() {
            return self.page_subject();
        }
        match self.family_of_record(id)? {
            Family::Laser => {
                let record = self
                    .manufacturing
                    .machine
                    .profiles
                    .find(id)
                    .filter(|p| !p.is_builtin())?
                    .clone();
                Some(Subject::Laser(LaserSubject {
                    profile: record.clone(),
                    copy: None,
                    record: Some(record),
                }))
            }
            Family::Cnc => {
                let record = self.manufacturing.cnc.find(id)?.clone();
                Some(Subject::Cnc(CncSubject {
                    values: record.values.clone(),
                    taken: record.travel_taken,
                    copy: None,
                    record: Some(record),
                }))
            }
            Family::Plotter | Family::Embroidery => None,
        }
    }

    /// The active output page's machine: its copy and page size, with the marks and the travel
    /// taken of the user record the copy came from.
    pub(super) fn page_subject(&self) -> Option<Subject> {
        if let Some(active) = self.active_copy() {
            let record = active
                .read
                .copy
                .id
                .as_deref()
                .and_then(|id| self.manufacturing.machine.profiles.find(id))
                .filter(|p| !p.is_builtin())
                .cloned();
            let mut profile = MachineProfile::generic_laser();
            profile.values = active.read.copy.values.clone();
            profile.work_area = active.page;
            if let Some(record) = &record {
                profile.travel_taken = record.travel_taken;
                profile
                    .read_from_machine
                    .clone_from(&record.read_from_machine);
                profile
                    .entered_over_read
                    .clone_from(&record.entered_over_read);
            }
            return Some(Subject::Laser(LaserSubject {
                profile,
                copy: Some((active.id, active.read.copy)),
                record,
            }));
        }
        let page = self.active_cnc()?;
        let record = page
            .copy
            .id
            .as_deref()
            .and_then(|id| self.manufacturing.cnc.find(id))
            .cloned();
        let mut values = page.copy.values.clone();
        values.work_area = page.page.size;
        Some(Subject::Cnc(CncSubject {
            values,
            taken: record.as_ref().and_then(|r| r.travel_taken),
            copy: Some((page.id, page.copy)),
            record,
        }))
    }
}
