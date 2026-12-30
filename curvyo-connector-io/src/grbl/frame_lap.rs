//! A looped frame's laps for GRBL (ADR zc4t decision 5): `LapWritten` once a lap's last line is
//! written, and the next lap appended to the same stream, so the planner never runs dry.

use curvyo_connector_core::{Event, Job};

use crate::grbl::controller::GrblController;
use crate::grbl::frame::FrameRefusal;

/// The lap of a looped frame that streams.
#[derive(Debug, Clone)]
pub(crate) struct LapRun {
    /// The prepared lines of the last lap the controller took: what a refused lap repeats.
    good: Vec<String>,
    /// `LapWritten` was raised for the lap that streams; the next lap was not appended yet.
    raised: bool,
    /// The controller had been homed when the loop began: the laps' travel check.
    homed: bool,
}

impl LapRun {
    /// The loop of a frame whose first lap is `lines`.
    pub(crate) fn new(lines: Vec<String>, homed: bool) -> Self {
        Self {
            good: lines,
            raised: false,
            homed,
        }
    }
}

impl GrblController {
    /// After lines went out: `LapWritten` once the lap's last line is written, never during a
    /// stop. A stream that ended or was replaced ends the loop.
    pub(super) fn note_lap(&mut self) {
        let Some(stream) = self.stream.as_ref() else {
            self.lap = None;
            return;
        };
        if self.stop.is_some() {
            return;
        }
        if let Some(lap) = self.lap.as_mut().filter(|lap| !lap.raised)
            && stream.all_written()
        {
            lap.raised = true;
            self.events.push(Event::LapWritten);
        }
    }

    /// `ControllerCommand::FrameLap`: the next lap is checked as a frame is, then appended. A lap
    /// that misses the travel repeats the last good one and says why (`LapRefused`); a frame the
    /// controller cannot take now is the frame stop.
    pub(super) fn frame_lap(&mut self, job: Option<&Job>) {
        if self.stop.is_some() || self.stream.is_none() {
            return;
        }
        let Some(job) = job else {
            return;
        };
        let Some(homed) = self
            .lap
            .as_ref()
            .filter(|lap| lap.raised)
            .map(|lap| lap.homed)
        else {
            return;
        };
        let checked = self.frame_lines(job, homed);
        let Some(lap) = self.lap.as_mut() else {
            return;
        };
        let lines = match checked {
            Ok(lines) => {
                lap.good.clone_from(&lines);
                lines
            }
            Err(FrameRefusal::Lap(detail)) => {
                self.events.push(Event::LapRefused { detail });
                lap.good.clone()
            }
            Err(FrameRefusal::Stop(detail)) => {
                let at = self.now;
                self.begin_stop(Some(detail), at);
                return;
            }
        };
        lap.raised = false;
        let owed = self.owed_bytes();
        if let Some(stream) = self.stream.as_mut() {
            stream.append(lines);
            stream.fill(owed, &mut self.out);
        }
        self.note_lap();
    }
}
