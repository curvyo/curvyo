//! `specs/zxzg-machine-maintenance` slice 3 (criteria 33, 34): the cut length of a 100 x 100 mm
//! square per dialect as the connector streams it, the plotter goldens of `curvyo-cutter-core`
//! read by path (no dependency on that crate), and `SubmitJob.step_um` on protocol 1.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{fixture, job_id};
use curvyo_connector_core::{
    CutMm, CutRun, Dialect, JobKind, JobMeter, Message, State, decode, encode,
};

/// Runs `text` through a meter as the controller would report it, all commands at once.
fn cut_of(dialect: Dialect, step_um: Option<u32>, text: &str) -> CutRun {
    let commands = dialect.command_count(text);
    let mut meter = JobMeter::new(dialect, step_um, Arc::from(text), 0);
    meter.observe(State::Ready, State::Running, Duration::ZERO);
    meter.progress(commands, Duration::from_secs(1));
    meter.take(Duration::from_secs(1)).1
}

/// The length within 0.1 % or 1 mm, whichever is larger (criterion 33).
fn assert_length(run: CutRun, expected_mm: u64, name: &str) {
    let CutRun::Measured(CutMm(mm)) = run else {
        panic!("{name}: {run:?}");
    };
    let tolerance = (expected_mm / 1_000).max(1);
    assert!(
        mm.abs_diff(expected_mm) <= tolerance,
        "{name}: {mm} mm, expected {expected_mm}"
    );
}

#[test]
fn ac33_34_a_100_mm_square_is_400_mm_in_every_dialect() {
    let cases = [
        ("square.plt", Dialect::Hpgl, Some(25)),
        // An older app sends no step: HPGL reads at its standard 25 µm.
        ("square.plt", Dialect::Hpgl, None),
        ("square_50um.gpgl", Dialect::Gpgl, Some(50)),
        ("square_100um.gpgl", Dialect::Gpgl, Some(100)),
        ("square.nc", Dialect::Gcode, None),
    ];
    for (file, dialect, step) in cases {
        let text = fixture(&format!("service/cut/{file}"));
        assert_length(cut_of(dialect, step, &text), 400, file);
    }
}

#[test]
fn ac34_a_gpgl_job_without_its_step_and_gcode_without_z_are_not_measured() {
    let gpgl = fixture("service/cut/square_50um.gpgl");
    assert_eq!(cut_of(Dialect::Gpgl, None, &gpgl), CutRun::NotMeasured);
    let laser = "G21\nG90\nM4 S0\nG1 X100 Y0 F3000 S500\nM5\n";
    assert_eq!(cut_of(Dialect::Gcode, None, laser), CutRun::NotMeasured);
}

#[test]
fn ac33_the_plotter_writers_goldens_read_their_known_lengths() {
    let cutter = |name: &str| {
        let path = format!(
            "{}/../curvyo-cutter-core/tests/fixtures/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(&path).unwrap()
    };
    // 50 mm squares: 200 mm; the Graphtec one draws a 40 mm line more.
    assert_length(
        cut_of(Dialect::Hpgl, Some(25), &cutter("cutter_hpgl_square.plt")),
        200,
        "hpgl",
    );
    assert_length(
        cut_of(Dialect::Gpgl, Some(50), &cutter("cutter_gpgl_square.gpgl")),
        200,
        "gpgl",
    );
    assert_length(
        cut_of(
            Dialect::Gpgl,
            Some(100),
            &cutter("cutter_graphtec_square.gpgl"),
        ),
        240,
        "graphtec",
    );
}

#[test]
fn ac33_a_stopped_job_counts_the_commands_the_device_took() {
    let text = fixture("service/cut/square.plt");
    let mut meter = JobMeter::new(Dialect::Hpgl, Some(25), Arc::from(text.as_str()), 0);
    // `IN`, `VS`, `FS`, `PU` and the `PD` of all four sides: stopped after line 5.
    meter.progress(5, Duration::from_secs(1));
    assert_eq!(
        meter.take(Duration::from_secs(1)).1,
        CutRun::Measured(CutMm(400))
    );
    let mut meter = JobMeter::new(Dialect::Hpgl, Some(25), Arc::from(text.as_str()), 0);
    meter.progress(4, Duration::from_secs(1));
    assert_eq!(
        meter.take(Duration::from_secs(1)).1,
        CutRun::Measured(CutMm(0))
    );
}

fn submit(step_um: Option<u32>) -> Message {
    Message::SubmitJob {
        job_id: job_id(),
        name: "square.gpgl".into(),
        kind: JobKind::Job,
        dialect: Dialect::Gpgl,
        mode: None,
        bytes: 52,
        sha256: "afdfb1bfea4a611e31fc3372a8960825bb26d849ab5c4de252388c182ac1b7cd".into(),
        step_um,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    }
}

#[test]
fn ac34_submit_job_carries_the_step_additively() {
    let golden = fixture("messages/submit_job_step_um.json");
    assert_eq!(encode(&submit(Some(50))).unwrap(), golden);
    assert_eq!(decode(&golden).unwrap(), submit(Some(50)));
    // Without a step the frame is the one of before, byte for byte.
    assert_eq!(
        encode(&submit(None)).unwrap(),
        fixture("messages/submit_job_gpgl.json")
    );
}

/// `SubmitJob` as a connector of the build before decodes it.
#[derive(Debug, PartialEq, serde::Deserialize)]
#[serde(tag = "type")]
enum Before {
    SubmitJob {
        job_id: curvyo_connector_core::Uuid,
        name: String,
        dialect: String,
        bytes: u64,
    },
}

#[test]
fn ac34_an_older_connector_ignores_the_step() {
    let golden = fixture("messages/submit_job_step_um.json");
    let before: Before = serde_json::from_str(&golden).unwrap();
    assert_eq!(
        before,
        Before::SubmitJob {
            job_id: job_id(),
            name: "square.gpgl".into(),
            dialect: "gpgl".into(),
            bytes: 52,
        }
    );
}
