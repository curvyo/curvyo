//! How `GrblController` holds a job at a tool change's `M0` and resumes it (`specs/0161-cnc-output`
//! criterion 99, adrs CN41): the `M0` is never sent, so GRBL stands Idle and takes jogs, Zero and
//! Home; a resume after the head moved rapids back to the change height first.

use curvyo_connector_core::Event;
use curvyo_connector_core::gcode_line::change_height;

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::reply::Report;
use crate::grbl::stream::Hold;

impl GrblController {
    /// A status report while the stream waits at an `M0`: the first `Idle` after every line
    /// before it was answered, with nothing else owed, reports the hold.
    pub(super) fn change_report(&mut self, report: &Report) {
        let reports = self.reports;
        let owed = self.owed.is_empty();
        let Some(stream) = self.stream.as_mut() else {
            return;
        };
        let Hold::Change {
            reported: false,
            moved,
        } = stream.hold
        else {
            return;
        };
        let settled = stream.drained()
            && stream.finished_at_report.is_some_and(|r| reports > r)
            && report.state == "Idle"
            && owed;
        if settled {
            stream.hold = Hold::Change {
                reported: true,
                moved,
            };
            self.events.push(Event::ChangeHeld);
        }
    }

    /// A jog or Home went out during the hold: the resume rapids to the change height first.
    pub(super) fn note_moved(&mut self) {
        if let Some(stream) = self.stream.as_mut()
            && let Hold::Change { reported, .. } = stream.hold
        {
            stream.hold = Hold::Change {
                reported,
                moved: true,
            };
        }
    }

    /// Whether a stream owns the link: none, or one held at a reported tool change.
    pub(super) fn stream_owns_link(&self) -> bool {
        self.stream.as_ref().is_some_and(|s| !s.change_reported())
    }

    /// Resume from a reported tool change's hold: `G90 G0 Z<z>` when the head moved (`<z>` the
    /// Z of the job's last `G0` before the `M0`), then the lines after the `M0`. True when the
    /// stream was held there.
    pub(super) fn resume_change(&mut self) -> bool {
        let Some(stream) = self.stream.as_mut().filter(|s| s.change_reported()) else {
            return false;
        };
        let moved = matches!(stream.hold, Hold::Change { moved: true, .. });
        let height = change_height(stream.before_change(), stream.before_change().len());
        stream.pass_change();
        stream.finished_at_report = None;
        if let Some(z) = height.filter(|_| moved) {
            let line = format!("G90 G0 Z{}", short(z));
            self.out.extend_from_slice(line.as_bytes());
            self.out.push(b'\n');
            self.owed.push_back(Owed::Line(line.len() + 1));
            self.events.push(Event::LineAdded { line });
        }
        // The job's own words follow: the connector's `M5` is no longer the last one.
        self.spindle_off = false;
        self.events.push(Event::Resumed);
        true
    }
}

/// `value` to the micrometre without trailing zeros ("30", "-1.5").
fn short(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}
