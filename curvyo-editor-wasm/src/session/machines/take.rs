//! The session's side of Differs from machine (`specs/cac8` slices 1 and 2): the block's rows as
//! JSON, the one undo step of Take from machine.

use curvyo_connector_core::ControllerSettings;
use curvyo_document_core::{MachineStep, PageCorner};
use serde_json::{Value, json};

use super::super::Session;
use super::difference_rows::{cnc_rows, laser_rows};
use super::read_input::{cnc_read, laser_read, reported};
use super::take_subject::{CncSubject, LaserSubject, Subject};
use super::undo::PageWrite;

/// The History name of a take.
const STEP_NAME: &str = "Take from machine";

impl Session {
    /// The block of a page (`id` empty) or of the maker's machine `id` as JSON
    /// `{"reported": true, "rows": [{key, name, text, spoken}]}`, `null` when the controller
    /// reported no settings or there is no such machine. Nothing is changed or sent.
    #[must_use]
    pub fn machine_differences_json(&self, id: &str, settings: &str) -> String {
        let Some(settings) = reported(settings) else {
            return "null".to_owned();
        };
        let rows = match self.take_subject(id) {
            Some(Subject::Laser(s)) => laser_rows(&curvyo_laser_core::differences(
                &s.profile,
                &laser_read(&settings),
            )),
            Some(Subject::Cnc(s)) => cnc_rows(&curvyo_cnc_core::machine_read::differences(
                &s.values,
                s.taken,
                &cnc_read(&settings),
            )),
            None => return "null".to_owned(),
        };
        let rows: Vec<Value> = rows
            .into_iter()
            .map(|r| json!({"key": r.key, "name": r.name, "text": r.text, "spoken": r.spoken}))
            .collect();
        json!({"reported": true, "rows": rows}).to_string()
    }

    /// Take from machine on a page (`id` empty) or on the maker's machine `id` (`specs/cac8`
    /// criterion 4): the controller's differing values go into the page's copy and its record in
    /// one undo step; for a machine other than the active page's the record takes them in one
    /// step and the pages follow through the offer. Nothing is sent to the controller. Whether
    /// anything changed.
    pub fn take_from_machine_of(&mut self, id: &str, settings: &str, now_ms: i64) -> bool {
        let Some(report) = reported(settings) else {
            return false;
        };
        if let Some(page) = self.page_subject()
            && (id.is_empty() || page_uses(&page, id))
        {
            if has_rows(&page, &report) {
                return match page {
                    Subject::Laser(s) => self.take_laser_page(s, &report, now_ms),
                    Subject::Cnc(s) => self.take_cnc_page(s, &report, now_ms),
                };
            }
            if id.is_empty() {
                return false;
            }
        }
        match self.take_subject(id) {
            Some(record) if has_rows(&record, &report) => self
                .machine_step(MachineStep::Edit, Some(STEP_NAME.to_owned()), |this| {
                    this.edit_machine_record(id, "take_from_machine", settings, now_ms)
                })
                .is_ok(),
            _ => false,
        }
    }

    fn take_laser_page(
        &mut self,
        s: LaserSubject,
        report: &ControllerSettings,
        now_ms: i64,
    ) -> bool {
        let read = laser_read(report);
        let Some((node, mut copy)) = s.copy else {
            return false;
        };
        let mut taken = s.profile;
        curvyo_laser_core::take_from_machine(&mut taken, &read);
        copy.values = taken.values.clone();
        let origin = copy.values.origin;
        let write = PageWrite {
            id: node,
            map: curvyo_laser_core::write_copy(&copy),
            size: taken.work_area,
            anchor: PageCorner {
                right: origin.is_right(),
                bottom: origin.is_bottom(),
            }
            .into(),
            contents: self.page_contents().unwrap_or_default(),
        };
        let record = s.record.map(|mut r| {
            curvyo_laser_core::take_from_machine(&mut r, &read);
            r
        });
        self.take_with_page(write, |this| {
            if let Some(next) = record {
                let id = next.id.clone();
                if let Some(w) = this
                    .manufacturing
                    .machine
                    .profiles
                    .update_record(&id, next, now_ms)
                {
                    this.manufacturing.machine.push_library_write(w);
                }
            }
        })
    }

    fn take_cnc_page(&mut self, s: CncSubject, report: &ControllerSettings, now_ms: i64) -> bool {
        use curvyo_cnc_core::machine_read::take_from_machine;
        let read = cnc_read(report);
        let Some((node, mut copy)) = s.copy else {
            return false;
        };
        let (mut values, mut taken) = (s.values, s.taken);
        take_from_machine(&mut values, &mut taken, &read);
        let size = values.work_area;
        copy.values = values;
        let write = PageWrite {
            id: node,
            map: curvyo_cnc_core::write_copy(&copy),
            size,
            anchor: curvyo_cnc_core::resize_anchor(&copy),
            contents: self.page_contents().unwrap_or_default(),
        };
        let record = s.record.map(|mut r| {
            take_from_machine(&mut r.values, &mut r.travel_taken, &read);
            r.modified = now_ms;
            r
        });
        self.take_with_page(write, |this| {
            if let Some(next) = record {
                let text = crate::session::cnc::write_record(&next);
                let id = next.id.clone();
                this.manufacturing.cnc.put(next);
                this.manufacturing
                    .machine
                    .queue(curvyo_laser_core::LibraryWrite::Write { id, text });
            }
        })
    }

    /// Runs `records` (the record writes) and the page write as one step "Take from machine".
    fn take_with_page(&mut self, write: PageWrite, records: impl FnOnce(&mut Self)) -> bool {
        let id = write.id;
        let before = self.document.pages();
        let written = self.machine_step_with(
            MachineStep::Edit,
            Some(STEP_NAME.to_owned()),
            &[write],
            records,
        );
        if written && let Some(output) = self.document.manufacturing(id).and_then(|m| m.page) {
            self.note_moved_pages(&before, &output.id);
        }
        written
    }
}

/// Whether a take would change anything of `subject`.
fn has_rows(subject: &Subject, report: &ControllerSettings) -> bool {
    match subject {
        Subject::Laser(s) => {
            !curvyo_laser_core::differences(&s.profile, &laser_read(report)).is_empty()
        }
        Subject::Cnc(s) => {
            !curvyo_cnc_core::machine_read::differences(&s.values, s.taken, &cnc_read(report))
                .is_empty()
        }
    }
}

/// Whether the page's machine is the record `id`.
fn page_uses(page: &Subject, id: &str) -> bool {
    match page {
        Subject::Laser(s) => s.record.as_ref().is_some_and(|r| r.id == id),
        Subject::Cnc(s) => s.record.as_ref().is_some_and(|r| r.id == id),
    }
}
