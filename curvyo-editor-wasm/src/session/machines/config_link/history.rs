//! Lets Ctrl+Z pass over the History steps of rows the connector holds (S1b-C27, Frage 0wpc B): an
//! edit made while the connector was out of reach is a step; once the machine is connected and
//! moved, an undo or redo acts on the step next to it, so it never writes to the connector.

use curvyo_document_core::StepRef;
use curvyo_laser_core::MachineProfile;
use machine_formats_core::gcode::MachineConfig;

use super::section::Values;
use crate::session::Session;
use crate::session::library_journal::{RecordKind, RecordTexts};

fn values_of(id: &str, text: &str) -> Option<Values> {
    let file = curvyo_laser_core::record_file_name(id);
    if let Ok(profile) = curvyo_laser_core::read_record(&file, text) {
        let profile: MachineProfile = profile;
        return Some(Values::Laser(Box::new(profile.values)));
    }
    crate::session::cnc::read_record(&file, text)
        .ok()
        .map(|p| Values::Cnc(Box::new(p.values)))
}

/// Whether the two texts of a record differ only in the rows the connector holds.
fn rows_only(record: &RecordTexts) -> bool {
    let (Some(before), Some(after)) = (&record.before, &record.after) else {
        return false;
    };
    let (Some(before), Some(after)) = (values_of(&record.id, before), values_of(&record.id, after))
    else {
        return false;
    };
    before.mode() == after.mode() && before.with(&after.config()) == after
}

impl Session {
    /// Whether the history step `step` is only an edit of rows of machines that are connected and
    /// moved now, so an undo or redo passes over it.
    pub(in crate::session) fn config_passes_over(&self, step: StepRef) -> bool {
        let Some((RecordKind::MachineEdit, records)) = self.library_journal.records_of(step) else {
            return false;
        };
        !records.is_empty()
            && records
                .iter()
                .all(|record| self.config_moved(&record.id) && rows_only(record))
    }
}

/// `text` of record `id` with the rows of `config` put in, `None` when it cannot be read.
fn text_with_rows(id: &str, text: &str, current: &str, config: &MachineConfig) -> Option<String> {
    let file = curvyo_laser_core::record_file_name(id);
    if let Ok(mut profile) = curvyo_laser_core::read_record(&file, text) {
        profile.modified = curvyo_laser_core::read_record(&file, current)
            .ok()?
            .modified;
        profile.values = match Values::Laser(Box::new(profile.values)).with(config) {
            Values::Laser(values) => *values,
            Values::Cnc(_) => return None,
        };
        return Some(curvyo_laser_core::write_record(&profile));
    }
    let mut profile = crate::session::cnc::read_record(&file, text).ok()?;
    profile.modified = crate::session::cnc::read_record(&file, current)
        .ok()?
        .modified;
    profile.values = match Values::Cnc(Box::new(profile.values)).with(config) {
        Values::Cnc(values) => *values,
        Values::Laser(_) => return None,
    };
    Some(crate::session::cnc::write_record(&profile))
}

impl Session {
    /// Before a step next to a passed-over one is undone or redone (S1b-C27): its texts take the
    /// rows the record holds now, so the "changed since" check sees only what the step changed
    /// and the connector's rows stay as they are.
    pub(in crate::session) fn config_rebase(&self, records: &mut [RecordTexts]) {
        for record in records.iter_mut() {
            let moved = self.config_moved(&record.id);
            let Some(current) = self.machine_record_text(&record.id) else {
                continue;
            };
            let Some(now) = moved.then(|| values_of(&record.id, &current)).flatten() else {
                continue;
            };
            let config = now.config();
            for text in [&mut record.before, &mut record.after] {
                if let Some(rebased) = text
                    .as_deref()
                    .and_then(|t| text_with_rows(&record.id, t, &current, &config))
                {
                    *text = Some(rebased);
                }
            }
        }
    }
}
