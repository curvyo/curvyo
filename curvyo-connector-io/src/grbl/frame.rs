//! The frame's start for GRBL (`specs/0118` 2b, adrs F6): the words are checked again, a homed
//! machine's travel is checked before the first byte, then the lines stream as a job's do (a
//! loop's next laps are `frame_lap.rs`).

use std::time::Duration;

use curvyo_connector_core::FrameRefusal as CheckRefusal;
use curvyo_connector_core::{Event, Job, JobMode, Millimetres, check_frame_power, frame_s_cap};

use crate::grbl::controller::{BUSY_WORDS, GrblController};
use crate::grbl::prepare::prepare;
use crate::grbl::texts;

/// The sentence of a frame the travel does not hold; `over` is the largest miss in millimetres.
#[must_use]
pub fn outside_travel(over: f64) -> String {
    format!("Outside the travel by {} mm", over.ceil().max(1.0))
}

/// Why a frame's lines do not go out: the frame stop, or a lap a loop repeats the last good
/// one for.
pub(super) enum FrameRefusal {
    /// The controller cannot take any frame now, or the text is no frame: nothing goes out.
    Stop(String),
    /// The frame misses the travel or its lines do not prepare: a loop keeps its last lap.
    Lap(String),
}

impl GrblController {
    /// `ControllerCommand::Frame`: streams `job` (the frame, never the held job) with the laser
    /// off. A laser mode of `$32=0` or unknown does not refuse it: the frame holds no `M3`, `M4`
    /// or `S` above 0. Failures end the frame through `JobFailedWith`; no byte is written then.
    /// A `looped` frame raises `LapWritten` at each lap's last written line (ADR zc4t).
    pub(super) fn frame(&mut self, job: Option<&Job>, homed: bool, looped: bool, at: Duration) {
        let Some(job) = job else {
            return;
        };
        if self.stop.is_some() {
            return;
        }
        match self.frame_lines(job, homed) {
            Err(FrameRefusal::Stop(detail) | FrameRefusal::Lap(detail)) => {
                self.events.push(Event::JobFailedWith {
                    elapsed_ms: 0,
                    detail,
                });
            }
            Ok(lines) => {
                let lap = looped.then(|| lines.clone());
                self.begin_stream(lines, at);
                self.lap = lap.map(|lines| crate::grbl::frame_lap::LapRun::new(lines, homed));
                self.note_lap();
            }
        }
    }

    /// The prepared lines of the frame `job`, after the second guard: the controller's state,
    /// the words of a frame, and a homed machine's travel before the first byte.
    pub(super) fn frame_lines(&self, job: &Job, homed: bool) -> Result<Vec<String>, FrameRefusal> {
        if let Some(word) = self
            .word
            .as_deref()
            .filter(|word| BUSY_WORDS.contains(word))
        {
            return Err(FrameRefusal::Stop(format!("Controller state: {word}")));
        }
        // Second guard behind the job machine: a frame may hold nothing that burns or cuts.
        let mode = if self.spindle {
            JobMode::Spindle
        } else {
            JobMode::Laser
        };
        // The cap from `$32=1` and `$30` as read, never the guarded laser mode (`specs/0140` 2).
        let (laser, s_max) = (self.settings.frame_laser_mode(), self.settings.s_max());
        let moves = match check_frame_power(&job.text, Some(mode), frame_s_cap(laser, s_max)) {
            Ok(checked) => checked.moves,
            Err(CheckRefusal::Power) => {
                let text = texts::frame_power_refused(laser, s_max);
                return Err(FrameRefusal::Stop(text.to_owned()));
            }
            Err(CheckRefusal::Words(_)) => {
                return Err(FrameRefusal::Stop("Not a frame".to_owned()));
            }
        };
        if let (true, Some(within), Some(mpos), true) =
            (homed, self.travel_box(), self.mpos, self.wco_seen)
            && let Err(over) = moves.fits(
                &within,
                [Millimetres(mpos[0]), Millimetres(mpos[1])],
                [Millimetres(self.wco[0]), Millimetres(self.wco[1])],
            )
        {
            return Err(FrameRefusal::Lap(outside_travel(over.0)));
        }
        prepare(&job.text).map_err(|refused| {
            FrameRefusal::Lap(texts::failed_at(refused.line, refused.cause.text()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_miss_is_named_in_whole_millimetres_rounded_up() {
        assert_eq!(outside_travel(0.2), "Outside the travel by 1 mm");
        assert_eq!(outside_travel(11.1), "Outside the travel by 12 mm");
        assert_eq!(outside_travel(12.0), "Outside the travel by 12 mm");
    }
}
