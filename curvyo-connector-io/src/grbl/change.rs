//! What `GrblController` does for the tool-change guide (`specs/3q0n` slice 7, ADR bnmk): the
//! lines the guide asks for at a hold, the `$#` read-back, the resume at a planned hold, and a
//! probe that did not touch, after which the stream stays held until Retry writes the measuring
//! lines again.

use curvyo_connector_core::{Event, Millimetres};

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::stream::Hold;

impl GrblController {
    /// The job has a tool-change plan: these are its measuring lines.
    pub(super) fn change_ranges(&mut self, ranges: &[(u32, u32)]) {
        self.next_ranges = Some(ranges.to_vec());
    }

    /// Whether the line last written is a measuring line of the plan.
    pub(super) fn measuring_line(&self) -> bool {
        self.change_planned
            && self
                .stream
                .as_ref()
                .is_some_and(|s| s.in_measure(&self.change_ranges))
    }

    /// A probe that did not touch, or a measuring line that failed: nothing more is written,
    /// GRBL is unlocked so Jog and Home work, and the job machine shows the failure. The head
    /// stays where it stopped.
    pub(super) fn park_probe(&mut self, text: String) {
        let Some(stream) = self.stream.as_mut() else {
            return;
        };
        stream.hold = Hold::Change {
            reported: true,
            moved: true,
        };
        self.parked = true;
        self.write_line("$X");
        self.events.push(Event::ChangeProbeFailed { text });
    }

    /// Writes `line` outside the job's stream; its answer is owed and ignored.
    fn write_line(&mut self, line: &str) {
        self.out.extend_from_slice(line.as_bytes());
        self.out.push(b'\n');
        self.owed.push_back(if line == "$X" {
            Owed::Unlock
        } else {
            Owed::Line(line.len() + 1)
        });
        self.events.push(Event::LineAdded {
            line: line.to_owned(),
        });
    }

    /// `ChangeLine`: a line of the guide while the job stands at a reported hold (`G49`,
    /// `G43.1`); nothing is written otherwise.
    pub(super) fn change_line(&mut self, line: &str) {
        if self.stop.is_none()
            && self
                .stream
                .as_ref()
                .is_some_and(super::stream::Stream::change_reported)
        {
            if line.starts_with("G43") {
                // The job leaves no tool length behind it: `G49` at its clean end (S7-C6).
                self.tool_length = true;
            } else if line.starts_with("G49") {
                self.tool_length = false;
            }
            self.write_line(line);
        }
    }

    /// `G49`: the tool length offset the guide stored is cleared; the job that waits for it
    /// ends after its answer.
    pub(super) fn write_g49(&mut self) {
        self.tool_length = false;
        self.clearing_length = true;
        self.write_line("G49");
    }

    /// `ChangeOffsets`: `$#`, whose `[TLO:]` is reported as `ChangeTlo`.
    pub(super) fn change_offsets(&mut self) {
        if self.stop.is_some()
            || !self
                .stream
                .as_ref()
                .is_some_and(super::stream::Stream::change_reported)
        {
            return;
        }
        self.out.extend_from_slice(b"$#\n");
        self.owed.push_back(Owed::Offsets);
        self.offsets_pending = true;
    }

    /// A `[PRB:x,y,z:1]` or `[TLO:z]` line GRBL printed.
    pub(super) fn on_change_line(&mut self, text: &str) {
        if !self.change_planned {
            return;
        }
        if let Some(inner) = text.strip_prefix("[PRB:").and_then(|t| t.strip_suffix(']')) {
            // `$#` prints the last probe too; only the answer to a probe line is a contact.
            if !self.offsets_pending
                && let Some((axes, hit)) = inner.rsplit_once(':')
            {
                let at = parse_axes(axes).filter(|_| hit == "1");
                self.events.push(Event::ChangeProbe(
                    at.map(|a| a.map(|v| Millimetres(self.settings.to_mm(v)))),
                ));
            }
        } else if let Some(z) = text
            .strip_prefix("[TLO:")
            .and_then(|t| t.strip_suffix(']'))
            .and_then(|t| t.trim().parse::<f64>().ok())
            && self.offsets_pending
        {
            self.events.push(Event::ChangeTlo(z));
        }
    }

    /// `ResumePlanned`: the hold's `M0` counts as answered; after a jog or Home the head first
    /// goes to `G53 G0 Z<safe>` (S7-C14, ADR 5r7c decision 8). True when the stream was held.
    pub(super) fn resume_planned(&mut self, to_safe_z: Option<f64>) -> bool {
        if self.stop.is_some() {
            // A Stop waits for its reset: nothing passes the hold (S7-C17).
            return true;
        }
        let Some(stream) = self.stream.as_mut().filter(|s| s.change_reported()) else {
            return false;
        };
        stream.pass_change();
        stream.finished_at_report = None;
        if let Some(z) = to_safe_z {
            self.write_line(&format!("G53 G0 Z{}", short(z)));
        }
        self.spindle_off = false;
        self.events.push(Event::Resumed);
        true
    }

    /// `ChangeReplay`: `$X`, `G53 G0 Z<safe>`, then the measuring lines from `first` again, as the
    /// same bytes of the job. False when a line is still in flight.
    pub(super) fn change_replay(&mut self, first: u32, safe_z: f64) -> bool {
        if self.stop.is_some() {
            return false;
        }
        let rewound = self.stream.as_mut().is_some_and(|s| s.rewind(first));
        if !rewound {
            return false;
        }
        self.write_line("$X");
        self.write_line(&format!("G53 G0 Z{}", short(safe_z)));
        true
    }
}

fn parse_axes(text: &str) -> Option<[f64; 3]> {
    let mut out = [0.0; 3];
    let mut n = 0;
    for (i, part) in text.split(',').enumerate() {
        *out.get_mut(i)? = part.trim().parse().ok()?;
        n += 1;
    }
    (n == 3).then_some(out)
}

/// `value` to the micrometre without trailing zeros ("-5", "-1.5").
fn short(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    //! The bytes of the guide's commands (`specs/3q0n` S7-C6, S7-C17): nothing passes a hold
    //! behind a Stop, and no tool length outlives a job.
    use std::time::Duration;

    use curvyo_connector_core::{ControllerCommand, Dialect, Event, Job, JobKind, JobMode, Uuid};

    use crate::controller::Controller;
    use crate::grbl::Timing;
    use crate::grbl::controller::GrblController;

    const IDLE: &[u8] = b"<Idle|MPos:0.000,0.000,0.000|FS:0,0>\n";

    fn job(text: &str) -> Job {
        Job {
            job_id: Uuid::nil(),
            name: "change.nc".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            text: text.into(),
        }
    }

    /// An identified spindle controller, Idle, with nothing written yet.
    fn idle() -> GrblController {
        let mut c = GrblController::new("/dev/ttyUSB0", 115_200, Timing::default(), Duration::ZERO)
            .with_spindle(true);
        c.identify = None;
        c.state = "Idle".to_owned();
        c.settings.set(32, "0");
        c.out.clear();
        c
    }

    fn command(c: &mut GrblController, command: &ControllerCommand, job: &Job) -> Vec<Event> {
        c.command(command, Some(job), Duration::from_millis(1))
    }

    /// Reads `bytes` and returns what went out and the events.
    fn read(c: &mut GrblController, bytes: &[u8]) -> (String, Vec<Event>) {
        let advance = c.advance(bytes, Duration::from_millis(2));
        (
            String::from_utf8_lossy(&advance.write).into_owned(),
            advance.events,
        )
    }

    /// The planned job `text` started and held at its `M0` (the second line).
    fn at_hold(text: &str) -> (GrblController, Job) {
        let mut c = idle();
        let job = job(text);
        command(&mut c, &ControllerCommand::ChangeRanges(Vec::new()), &job);
        let start = ControllerCommand::Start { job_id: job.job_id };
        command(&mut c, &start, &job);
        assert_eq!(String::from_utf8_lossy(&c.out), "G21\n");
        c.out.clear();
        let mut events = read(&mut c, b"ok\n").1;
        events.extend(read(&mut c, IDLE).1);
        events.extend(read(&mut c, IDLE).1);
        assert!(events.contains(&Event::ChangeHeld), "{events:?}");
        (c, job)
    }

    #[test]
    fn after_stop_no_resume_byte_no_guide_line_and_no_job_line_goes_out() {
        let (mut c, job) = at_hold("G21\nM0\nG0 X1\n");
        command(&mut c, &ControllerCommand::Stop, &job);
        let stop = String::from_utf8_lossy(&std::mem::take(&mut c.out)).into_owned();
        assert!(stop.contains('\u{18}'), "the reset: {stop:?}");
        for late in [
            ControllerCommand::ResumePlanned {
                to_safe_z: Some(-5.0),
            },
            ControllerCommand::Resume,
            ControllerCommand::ChangeLine("G43.1 Z2".to_owned()),
            ControllerCommand::ChangeOffsets,
            ControllerCommand::ChangeReplay {
                first: 1,
                last: 1,
                safe_z: -5.0,
            },
        ] {
            let events = command(&mut c, &late, &job);
            assert!(c.out.is_empty(), "{late:?}: {:?}", c.out);
            assert!(!events.contains(&Event::Resumed), "{late:?}");
        }
        let (after, events) = read(&mut c, b"Grbl 1.1h ['$' for help]\n");
        assert!(events.contains(&Event::Stopped), "{events:?}");
        let (more, _) = read(&mut c, IDLE);
        let sent = after + &more;
        assert!(!sent.contains('~'), "{sent:?}");
        assert!(!sent.contains('G'), "no G line after the stop: {sent:?}");
    }

    #[test]
    fn a_job_that_stored_a_tool_length_clears_it_and_ends_after_the_answer() {
        let (mut c, job) = at_hold("G21\nM0\nG0 X1\n");
        command(
            &mut c,
            &ControllerCommand::ChangeLine("G43.1 Z3".to_owned()),
            &job,
        );
        assert_eq!(
            String::from_utf8_lossy(&std::mem::take(&mut c.out)),
            "G43.1 Z3\n"
        );
        read(&mut c, b"ok\n");
        let resume = ControllerCommand::ResumePlanned { to_safe_z: None };
        command(&mut c, &resume, &job);
        let (sent, _) = read(&mut c, b"");
        let sent = String::from_utf8_lossy(&std::mem::take(&mut c.out)).into_owned() + &sent;
        assert!(sent.contains("G0X1\n"), "{sent:?}");
        read(&mut c, b"ok\n");
        let (sent, events) = read(&mut c, IDLE);
        let (sent2, events2) = read(&mut c, IDLE);
        let sent = sent + &sent2;
        assert_eq!(sent.matches("G49\n").count(), 1, "{sent:?}");
        assert!(
            ![events, events2]
                .concat()
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. })),
            "the job waits for the answer of its G49"
        );
        read(&mut c, b"ok\n");
        let (_, events) = read(&mut c, IDLE);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. })),
            "{events:?}"
        );
        assert!(!c.tool_length);
    }

    #[test]
    fn a_job_without_a_tool_length_ends_with_no_g49() {
        let mut c = idle();
        let job = job("G21\nG0 X1\n");
        let start = ControllerCommand::Start { job_id: job.job_id };
        command(&mut c, &start, &job);
        assert_eq!(String::from_utf8_lossy(&c.out), "G21\nG0X1\n");
        c.out.clear();
        read(&mut c, b"ok\nok\n");
        let (a, mut events) = read(&mut c, IDLE);
        let (b, more) = read(&mut c, IDLE);
        events.extend(more);
        assert!(!(a + &b).contains("G49"));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. }))
        );
    }

    #[test]
    fn a_job_that_sets_its_own_tool_length_gets_one_g49_at_its_end() {
        let mut c = idle();
        let job = job("G21\nG43.1 Z3\nG0 X1\n");
        let start = ControllerCommand::Start { job_id: job.job_id };
        command(&mut c, &start, &job);
        assert_eq!(String::from_utf8_lossy(&c.out), "G21\nG43.1Z3\nG0X1\n");
        c.out.clear();
        let (_, mut events) = read(&mut c, b"ok\nok\nok\n");
        let (a, more) = read(&mut c, IDLE);
        events.extend(more);
        let (b, more) = read(&mut c, IDLE);
        events.extend(more);
        assert_eq!(a + &b, "G49\n");
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. })),
            "the job waits for the answer of its G49"
        );
        read(&mut c, b"ok\n");
        let (_, events) = read(&mut c, IDLE);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::JobFinished { .. }))
        );
    }

    #[test]
    fn a_tool_length_still_set_is_cleared_before_the_next_jobs_first_line() {
        let mut c = idle();
        c.tool_length = true;
        let job = job("G21\nG0 X1\n");
        let start = ControllerCommand::Start { job_id: job.job_id };
        command(&mut c, &start, &job);
        let sent = String::from_utf8_lossy(&c.out).into_owned();
        assert!(sent.starts_with("G49\nG21\n"), "{sent:?}");
    }

    #[test]
    fn a_reset_clears_the_record_of_a_tool_length() {
        let (mut c, job) = at_hold("G21\nM0\nG0 X1\n");
        command(
            &mut c,
            &ControllerCommand::ChangeLine("G43.1 Z3".to_owned()),
            &job,
        );
        assert!(c.tool_length);
        command(&mut c, &ControllerCommand::Stop, &job);
        read(&mut c, b"Grbl 1.1h ['$' for help]\n");
        assert!(
            !c.tool_length,
            "GRBL's reset clears G43.1 (ADR 5r7c decision 6)"
        );
    }
}
