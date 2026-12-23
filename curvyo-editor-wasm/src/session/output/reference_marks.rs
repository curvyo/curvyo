//! The session's calls for the Reference marks of the active laser page (`specs/x0k2-continue-job`
//! criteria 35 and 36, adrs X14; UX notes 18.2 to 18.4).

use curvyo_document_core::{
    MOVE_REFERENCE_MARK_COMMIT_LABEL, REFERENCE_MARKS_OFF_COMMIT_LABEL,
    REFERENCE_MARKS_ON_COMMIT_LABEL,
};
use curvyo_laser_core::job::{
    MoveKind, PointUm, REFERENCE_MARKS_FIELD, Start, mm_of_um, moved_pair, read_output_settings,
    um_of_mm,
};
use serde::Serialize;
use serde_json::json;

use super::super::Session;

/// The reason line when the job makes no marks although the switch is on (UX notes 18.2).
const HEAD_POSITION: &str = "No marks: Start is Head position";

/// The reason line when the pair cannot be placed at least 10 mm apart inside the bed (Frage spka
/// A, the mill's words; a Proposal until the customer answers).
const NO_ROOM: &str = "No marks: no room beside the work";

/// Why a job with the switch on makes no marks, `None` when it makes them, the switch is off or the
/// job burns nothing (UX notes 18.2, 18.3: an empty page draws and says nothing).
fn reason_of(on: bool, made: bool, start: Start, burns: bool) -> Option<&'static str> {
    if !on || made {
        return None;
    }
    if start == Start::HeadPosition {
        return Some(HEAD_POSITION);
    }
    burns.then_some(NO_ROOM)
}

/// The Reference marks row of the Output group, after the Start pick.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReferenceMarksView {
    /// Whether the switch is on.
    pub on: bool,
    /// Why the job makes no marks while the switch is on; the row stays on and enabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    /// The two centres in page mm (page origin top-left) when the job makes marks, for the canvas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[[f64; 2]; 2]>,
}

impl Session {
    /// The Reference marks switch of the active laser page: on writes `{"on": true}` (both marks at
    /// their default places), off removes the register; one step "Reference marks on" or
    /// "Reference marks off". `false` off a laser page or when nothing changes.
    pub fn set_reference_marks(&mut self, on: bool) -> bool {
        if self.active_cnc().is_some() {
            return self.set_cnc_reference_marks(on);
        }
        let Some(manufacturing) = self.active_manufacturing() else {
            return false;
        };
        let stored = read_output_settings(&manufacturing).reference_marks;
        // Switching on a page whose marks were moved keeps nothing: both go back to the default
        // places only through off and on (UX notes 18.2).
        if on == stored.on() {
            return false;
        }
        let (value, label) = if on {
            (Some(json!({ "on": true })), REFERENCE_MARKS_ON_COMMIT_LABEL)
        } else {
            (None, REFERENCE_MARKS_OFF_COMMIT_LABEL)
        };
        let id = manufacturing.id;
        self.recording_unguarded(|this| {
            this.document
                .set_process_register(id, REFERENCE_MARKS_FIELD, value.as_ref(), label)
                .unwrap_or(false)
        })
    }

    /// Drags mark `index` (0 or 1) to the page point `(x_mm, y_mm)` (page origin top-left): it stays
    /// inside the bed and 10 mm from the other mark, and both places are stored, in one step "Move
    /// reference mark". `false` without marks, for another index, or when nothing changes.
    pub fn move_reference_mark(&mut self, index: u32, x_mm: f64, y_mm: f64) -> bool {
        if self.active_cnc().is_some() {
            return self.move_cnc_reference_mark(index, x_mm, y_mm);
        }
        let Some(manufacturing) = self.active_manufacturing() else {
            return false;
        };
        let (Ok(index), true) = (usize::try_from(index), x_mm.is_finite() && y_mm.is_finite())
        else {
            return false;
        };
        let Some(job) = self.laser_job() else {
            return false;
        };
        let (Some(centres), true) = (
            job.built.job.marks,
            read_output_settings(&manufacturing).reference_marks.on() && index < 2,
        ) else {
            return false;
        };
        let to = PointUm::new(um_of_mm(x_mm), um_of_mm(y_mm));
        let pair = moved_pair(centres, index, to, job.built.job.frame, job.built.job.shift);
        if pair == centres {
            return false;
        }
        let value = json!({
            "on": true,
            "at_um": pair.map(|p| [p.x, p.y]),
        });
        let id = manufacturing.id;
        self.recording_unguarded(|this| {
            this.document
                .set_process_register(
                    id,
                    REFERENCE_MARKS_FIELD,
                    Some(&value),
                    MOVE_REFERENCE_MARK_COMMIT_LABEL,
                )
                .unwrap_or(false)
        })
    }

    /// The Reference marks row of the Output group of the active laser page.
    pub(super) fn reference_marks_view(job: &super::job_cache::PageJob) -> ReferenceMarksView {
        let setting = job.input.reference_marks;
        let marks = job.built.job.marks;
        let burns = job
            .built
            .job
            .moves
            .iter()
            .any(|m| matches!(m.kind, MoveKind::Burn { .. } | MoveKind::Sweep { .. }));
        let reason = reason_of(setting.on(), marks.is_some(), job.input.start, burns);
        ReferenceMarksView {
            on: setting.on(),
            reason,
            at: marks.map(|m| m.map(|p| [mm_of_um(p.x), mm_of_um(p.y)])),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_line_names_head_position_or_no_room_and_stays_silent_otherwise() {
        let reason = reason_of;
        assert_eq!(
            reason(true, false, Start::HeadPosition, true),
            Some(HEAD_POSITION)
        );
        assert_eq!(
            reason(true, false, Start::MachineOrigin, true),
            Some(NO_ROOM)
        );
        assert_eq!(
            reason(true, false, Start::MachineOrigin, false),
            None,
            "an empty job says nothing"
        );
        assert_eq!(
            reason(true, true, Start::MachineOrigin, true),
            None,
            "marks made"
        );
        assert_eq!(
            reason(false, false, Start::HeadPosition, true),
            None,
            "switch off"
        );
    }
}
