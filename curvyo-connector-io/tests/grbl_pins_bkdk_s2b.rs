//! `specs/bkdk-canonical-machine-interface` slice 2b, step Q6: the GRBL controller against the
//! virtual grblHAL, driven by hand and in one process. A pin by hand (S2b-C10), the values the
//! connector knows (S2b-C13) and the off words at a job's end (S2b-C8).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{ControllerCommand, Dialect, Event, Job, JobKind, JobMode, Uuid};
use curvyo_connector_io::controller::Controller;
use curvyo_connector_io::grbl::{GrblController, Timing};

const DT: Duration = Duration::from_millis(10);

struct Rig {
    c: GrblController,
    vg: VirtualGrbl,
    at: Duration,
    events: Vec<Event>,
    notices: Vec<String>,
}

fn rig() -> Rig {
    let mut settings = GrblSettings::default();
    for (n, v) in [(30, "1000"), (32, "1")] {
        settings.set(n, v).unwrap();
    }
    let mut rig = Rig {
        c: GrblController::new(
            "/dev/ttyVirtual",
            115_200,
            Timing::default(),
            Duration::ZERO,
        ),
        vg: VirtualGrbl::grblhal(settings),
        at: Duration::ZERO,
        events: Vec::new(),
        notices: Vec::new(),
    };
    rig.until(|r| r.c.info().is_some());
    rig.events.clear();
    rig
}

impl Rig {
    fn step(&mut self) {
        self.at += DT;
        let out = self.vg.advance(0.01);
        let advance = self.c.advance(&out, self.at);
        self.vg.receive(&advance.write);
        self.events.extend(advance.events);
        self.notices.extend(advance.notices);
    }

    fn until(&mut self, done: impl Fn(&mut Self) -> bool) {
        for _ in 0..5_000 {
            if done(self) {
                return;
            }
            self.step();
        }
        panic!("condition not reached; events {:?}", self.events);
    }

    fn command(&mut self, command: &ControllerCommand, job: Option<&Job>) {
        let events = self.c.command(command, job, self.at);
        self.events.extend(events);
    }

    fn set_pin(&mut self, line: &str) {
        self.command(
            &ControllerCommand::SetPin {
                line: line.to_owned(),
            },
            None,
        );
    }

    fn answer(&mut self) -> Event {
        self.until(|r| {
            r.events
                .iter()
                .any(|e| matches!(e, Event::PinAnswered { .. }))
        });
        let at = self
            .events
            .iter()
            .position(|e| matches!(e, Event::PinAnswered { .. }))
            .unwrap();
        self.events.remove(at)
    }

    fn start(&mut self, text: &str) {
        let job = Job {
            job_id: Uuid::nil(),
            name: "pins.gcode".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Laser),
            text: text.into(),
        };
        self.command(&ControllerCommand::Start { job_id: job.job_id }, Some(&job));
    }

    fn ended(&self) -> Option<&Event> {
        self.events.iter().find(|e| {
            matches!(
                e,
                Event::JobFinished { .. } | Event::JobFailedWith { .. } | Event::Stopped
            )
        })
    }

    fn finish(&mut self) -> Event {
        self.until(|r| r.ended().is_some());
        self.ended().unwrap().clone()
    }
}

/// Whether the machine received `line` (blanks do not count).
fn has(rig: &Rig, line: &str) -> bool {
    let flat = |l: &str| l.replace(' ', "");
    rig.vg.lines.iter().any(|l| flat(l) == flat(line))
}

const PIN_JOB: &str = "G21\nG90\nM4 S0\nM64 P3\nG1 X5 F600 S100\nM5\n";

#[test]
fn s2b_c10_a_pin_by_hand_with_no_job_writes_the_word_and_answers_on_ok() {
    let mut rig = rig();
    rig.set_pin("M64 P3");
    assert_eq!(
        rig.answer(),
        Event::PinAnswered {
            pin: 3,
            error: None,
            busy: false
        }
    );
    assert_eq!(rig.vg.pins(), [(3, 100)]);
    assert_eq!(
        rig.c.pins(),
        [(3, 100)],
        "S2b-C13: the value the connector set"
    );
    rig.set_pin("M68 E1 Q40");
    assert_eq!(
        rig.answer(),
        Event::PinAnswered {
            pin: 1,
            error: None,
            busy: false
        }
    );
    assert_eq!(rig.c.pins(), [(1, 40), (3, 100)]);
}

#[test]
fn s2b_c10_an_error_on_the_word_leaves_the_value_and_gives_the_controllers_cause() {
    let mut rig = rig();
    rig.vg.script_error("M64", 20);
    rig.set_pin("M64 P3");
    let Event::PinAnswered { pin, error, .. } = rig.answer() else {
        unreachable!()
    };
    assert_eq!(pin, 3);
    assert!(error.unwrap().contains("error 20"));
    assert_eq!(rig.c.pins(), [], "the value stands as it was: unknown");
    assert_eq!(rig.vg.pins(), []);
}

#[test]
fn s2b_c11_a_pin_word_waits_while_job_lines_are_in_flight() {
    let mut rig = rig();
    rig.start(PIN_JOB);
    rig.set_pin("M65 P4");
    let Event::PinAnswered { error, .. } = rig.answer() else {
        unreachable!()
    };
    assert_eq!(
        error.as_deref(),
        Some("The controller is still taking the job's lines")
    );
    assert!(
        !rig.vg.lines.iter().any(|l| l.contains("P4")),
        "nothing written"
    );
}

#[test]
fn s2b_c13_the_pins_of_a_jobs_own_words_are_known_after_ok() {
    let mut rig = rig();
    rig.start("G21\nG90\nM4 S0\nM64 P3\nG4 P0\nG1 X5 F600 S100\nG4 P2\nM5\n");
    rig.until(|r| r.c.pins() == [(3, 100)]);
    rig.finish();
}

#[test]
fn s2b_c8_a_pin_a_job_left_on_gets_its_off_word_before_done() {
    let mut rig = rig();
    rig.start(PIN_JOB);
    let end = rig.finish();
    assert!(matches!(end, Event::JobFinished { .. }), "{end:?}");
    assert_eq!(rig.vg.pin_log.last(), Some(&(3, 0)));
    assert!(has(&rig, "M65 P3"), "{:?}", rig.vg.lines);
    assert_eq!(rig.c.pins(), [(3, 0)]);
}

#[test]
fn s2b_c8_an_analog_pin_is_switched_off_by_its_q0_word() {
    let mut rig = rig();
    rig.start("G21\nG90\nM4 S0\nM68 E1 Q60\nG1 X5 F600 S100\nM5\n");
    rig.finish();
    assert!(has(&rig, "M68 E1 Q0"), "{:?}", rig.vg.lines);
    assert_eq!(rig.vg.pins(), [(1, 0)]);
}

#[test]
fn s2b_c8_a_job_that_switched_its_pin_off_itself_gets_no_second_word() {
    let mut rig = rig();
    rig.start("G21\nG90\nM4 S0\nM64 P3\nG1 X5 F600 S100\nM65 P3\nM5\n");
    let end = rig.finish();
    assert!(matches!(end, Event::JobFinished { .. }), "{end:?}");
    assert_eq!(
        rig.vg
            .lines
            .iter()
            .filter(|l| l.replace(' ', "") == "M65P3")
            .count(),
        1,
        "{:?}",
        rig.vg.lines
    );
}

#[test]
fn s2b_c8_stop_takes_the_pins_off_and_then_ends_the_job() {
    let mut rig = rig();
    // the machine stands still at a tool change's hold, so the reset raises no alarm
    rig.start("G21\nG90\nM4 S0\nM64 P3\nG1 X5 F600 S100\nM5\nM0\nG1 X8 F600\n");
    rig.until(|r| r.c.pins() == [(3, 100)]);
    for _ in 0..300 {
        rig.step();
    }
    rig.command(&ControllerCommand::Stop, None);
    let end = rig.finish();
    assert_eq!(end, Event::Stopped, "{:?} {:?}", rig.events, rig.vg.lines);
    assert_eq!(rig.vg.pin_log.last(), Some(&(3, 0)), "{:?}", rig.vg.lines);
    assert_eq!(rig.c.pins(), [(3, 0)]);
}

#[test]
fn s2b_c8_a_stop_that_ends_in_an_alarm_writes_no_off_word() {
    let mut rig = rig();
    rig.start("G21\nG90\nM4 S0\nM64 P3\nG1 X500 F60 S100\nM5\n");
    rig.until(|r| r.c.pins() == [(3, 100)]);
    // a reset while moving: GRBL raises alarm 3 and the pin stays as it is
    rig.command(&ControllerCommand::Stop, None);
    rig.until(|r| r.events.iter().any(|e| matches!(e, Event::Alarm { .. })));
    assert!(!has(&rig, "M65 P3"));
}

#[test]
fn s2b_c8_an_off_word_the_controller_refuses_is_a_log_line_and_the_final_status() {
    let mut rig = rig();
    rig.vg.script_error("M65", 20);
    rig.start(PIN_JOB);
    let Event::JobFailedWith { detail, .. } = rig.finish() else {
        panic!("{:?}", rig.events)
    };
    assert!(detail.contains("error 20"), "{detail}");
    assert!(
        rig.notices
            .iter()
            .any(|n| n.contains("Pin 3 off") && n.contains("error 20")),
        "{:?}",
        rig.notices
    );
}

#[test]
fn s2b_c8_no_off_word_goes_out_in_an_alarm() {
    let mut rig = rig();
    rig.start("G21\nG90\nM4 S0\nM64 P3\nG1 X500 F60 S100\nM5\n");
    rig.until(|r| r.c.pins() == [(3, 100)]);
    rig.vg.raise_alarm(1);
    rig.until(|r| r.events.iter().any(|e| matches!(e, Event::Alarm { .. })));
    // nothing goes out while the alarm stands; the pin is owed its off word at the next Idle
    assert!(!has(&rig, "M65 P3"), "{:?}", rig.vg.lines);
    rig.until(|r| has(r, "M65 P3"));
}

#[test]
fn s2b_c8_a_pin_set_by_hand_is_off_at_the_next_jobs_end() {
    let mut rig = rig();
    rig.set_pin("M64 P5");
    rig.answer();
    rig.start("G21\nG90\nM4 S0\nG1 X5 F600 S100\nM5\n");
    let end = rig.finish();
    assert!(matches!(end, Event::JobFinished { .. }));
    assert_eq!(rig.vg.pins(), [(5, 0)]);
}

#[test]
fn s2b_c8_a_job_without_pins_writes_no_off_word() {
    let mut rig = rig();
    rig.start("G21\nG90\nM4 S0\nG1 X5 F600 S100\nM5\n");
    rig.finish();
    assert_eq!(rig.vg.pin_log, []);
    assert_eq!(rig.c.pins(), []);
}
