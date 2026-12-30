//! How the GRBL controller starts a job, begins a stream, begins a stop.

use super::{BUSY_WORDS, Duration, Event, GrblController, Hold, Job, Stop, Stream, prepare, texts};

impl GrblController {
    pub(super) fn start(&mut self, job: Option<&Job>, at: Duration) {
        let Some(job) = job else {
            return;
        };
        if self.stop.is_some() {
            // A stop is still being confirmed; its end decides, never a new stream.
            return;
        }
        if self.write.is_some() {
            // A settings write in flight is milliseconds, but the job machine already took the
            // start: it ends as a failed job rather than waiting for a stream that never comes.
            self.events.push(Event::JobFailedWith {
                elapsed_ms: 0,
                detail: texts::WRITE_IN_FLIGHT.to_owned(),
            });
            return;
        }
        let mode = self.guarded_laser_mode(&self.settings);
        let refusal = match (mode, self.word.as_deref()) {
            (None, _) => Some(texts::LASER_MODE_UNKNOWN.to_owned()),
            (_, Some(word)) if BUSY_WORDS.contains(&word) => {
                Some(format!("Controller state: {word}"))
            }
            _ => None,
        };
        if let Some(detail) = refusal {
            // Second guard behind the job machine's refusal of `SubmitJob` (G34, G4).
            self.events.push(Event::JobFailedWith {
                elapsed_ms: 0,
                detail,
            });
            return;
        }
        if mode == Some(false) {
            // Lasering without GRBL's laser mode is refused before the first byte (Frage 240 B).
            self.events.push(Event::JobFailedWith {
                elapsed_ms: 0,
                detail: texts::LASER_MODE_OFF.to_owned(),
            });
            return;
        }
        match prepare(&job.text) {
            Err(refused) => self.events.push(Event::JobFailedWith {
                elapsed_ms: 0,
                detail: texts::failed_at(refused.line, refused.cause.text()),
            }),
            Ok(lines) => {
                let stream = self.addon_stream(Stream::new(lines, at), &job.text);
                self.begin(stream);
            }
        }
    }

    /// `stream` held for the add-on hooks when the connector drives any: the job's markers of a
    /// configured add-on wait for their `set`; a marker of another id passes as the comment it is,
    /// with a terminal line.
    pub(in crate::grbl) fn addon_stream(&mut self, mut stream: Stream, text: &str) -> Stream {
        use curvyo_connector_core::addon::{MarkerRead, read_marker};
        if self.addon_ids.is_empty() {
            return stream;
        }
        let mut markers = std::collections::BTreeMap::new();
        for (line, raw) in (1_u32..).zip(text.lines()) {
            match read_marker(raw.trim()) {
                MarkerRead::Marker { id, value } if self.addon_ids.contains(&id) => {
                    markers.insert(line, (id, value));
                }
                MarkerRead::Line => {}
                MarkerRead::Marker { .. } | MarkerRead::Bad => self.notices.push(format!(
                    "Job line {line}: add-on marker not configured, passed on"
                )),
            }
        }
        stream.hold_for_addons(markers);
        stream
    }

    /// Streams the prepared `lines`: a job's or a frame's.
    pub(in crate::grbl) fn begin_stream(&mut self, lines: Vec<String>, at: Duration) {
        self.begin(Stream::new(lines, at));
    }

    /// Streams `stream`: a job's, a frame's or a restart's.
    pub(in crate::grbl) fn begin(&mut self, mut stream: Stream) {
        // A new stream ends any loop; a looped frame sets its own after this.
        self.lap = None;
        self.spindle_off = false;
        self.clearing_length = false;
        if self.tool_length {
            // A tool length the connector set was not cleared yet: before the first motion.
            self.write_g49();
            self.clearing_length = false;
        }
        // A job that sets its own offset gets the same `G49` at its clean end.
        self.tool_length = stream.sets_tool_length();
        // The plan the job machine announced belongs to this one stream; a frame or a job
        // without a plan clears it.
        self.change_planned = self.next_ranges.is_some();
        self.change_ranges = self.next_ranges.take().unwrap_or_default();
        self.parked = false;
        self.offsets_pending = false;
        // A probe may have left GRBL relative: `G90` before the first line of any stream.
        self.restore_absolute();
        stream.fill(self.owed_bytes(), &mut self.out);
        self.relative |= stream.take_sent_relative();
        self.pins_written(&mut stream);
        if stream.drained() {
            stream.finished_at_report = Some(self.reports);
        }
        if stream.answered() > 0 {
            self.events.push(Event::Progress {
                line: stream.answered(),
                elapsed_ms: 0,
            });
        }
        self.stream = Some(stream);
    }

    /// Starts the stop of G12 for the maker's Stop (`failure` `None`) or a failing job; also for
    /// the Home command's homing, which GRBL ends by the reset alone (G9).
    pub(in crate::grbl) fn begin_stop(&mut self, failure: Option<String>, at: Duration) {
        if self.stop.is_some() {
            return;
        }
        self.fresh = None;
        if self.recheck.take().is_some() {
            // A restart that waits for its `$$` wrote nothing that moves: it ends at once.
            self.events.push(Event::Stopped);
            return;
        }
        let (held, homing, hold_sent) = match self.stream.as_ref() {
            // GRBL stands Idle in a tool change's hold, grblHAL in its Tool state, and `!` does
            // nothing there: the reset goes out at once (CN41).
            Some(stream) => (
                matches!(stream.hold, Hold::Held { .. } | Hold::Tool) || stream.change_reported(),
                stream.system_in_flight() || self.word.as_deref() == Some("Home"),
                matches!(stream.hold, Hold::Requested(_)),
            ),
            None if self.home_in_flight() => (false, true, false),
            // The pulse block or a jog that did not settle: hold, then reset, as for a stream.
            None if self.pulsing() || self.jogging() => (false, false, false),
            None => return,
        };
        self.start_stop((held, homing, hold_sent), failure, at);
    }

    /// The stop of G12 from what GRBL holds: `(held, homing, hold_sent)` as [`Stop::start`].
    pub(in crate::grbl) fn start_stop(
        &mut self,
        (held, homing, hold_sent): (bool, bool, bool),
        failure: Option<String>,
        at: Duration,
    ) {
        let limits = (self.timing.hold, self.timing.banner);
        self.stop = Some(Stop::start(
            held,
            homing,
            hold_sent,
            failure,
            limits,
            at,
            &mut self.out,
        ));
    }
}
