//! `specs/bkdk-canonical-machine-interface` S4-C13: a `FluidNC` laser machine behind a GRBL connector
//! pointed at the built-in virtual GRBL (a pseudo-terminal). `FluidNC` speaks GRBL's protocol; the
//! virtual GRBL is not `FluidNC`, it only takes the words the `laser-fluidnc` table (which is the GRBL
//! row) writes. The lines it receives equal the golden with the virtual GRBL's `$30` as the scale.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use common::virtual_pty::connected_with_settings;
use common::{WAIT, state_of, wait_for, wait_state};
use curvyo_connector_core::virtual_grbl::VirtualGrbl;
use curvyo_connector_core::{JobResult, Message, State};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::job_send::{ConfigWrite, SendError};
use serde_json::json;

const JOB: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/raster_grey_m4.ngc");
const GOLDEN: &str = include_str!(
    "../../curvyo-connector-core/tests/fixtures/canonical/raster_grey_m4.laser-fluidnc.s255.gcode"
);

/// `$30` of the golden's scale (its `S255` is the controller's maximum), laser mode on.
const LASER: [(u16, &str); 3] = [(22, "0"), (30, "255"), (32, "1")];

fn sent(grbl: &Arc<Mutex<VirtualGrbl>>) -> Vec<String> {
    grbl.lock()
        .unwrap()
        .lines
        .iter()
        .map(|l| l.replace(' ', ""))
        .collect()
}

fn expected(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.replace(' ', ""))
        .filter(|l| !l.is_empty() && !l.starts_with('(') && !l.starts_with(';'))
        .collect()
}

fn store_fluidnc(c: &mut Connection) {
    let laser = json!({"format": 1, "laser": {"dialect": "laser-fluidnc"}});
    assert!(matches!(
        c.machine_config_call(laser, None).unwrap(),
        ConfigWrite::Stored(_)
    ));
}

#[test]
fn s4_c13_the_virtual_grbl_gets_the_fluidnc_golden_with_its_dollar_30_and_runs_to_done() {
    connected_with_settings(false, &LASER, |c, pty, _| {
        store_fluidnc(c);
        let from = sent(&pty.grbl).len();
        let job = c
            .send_file_text("raster.ngc", JOB, Instant::now() + WAIT)
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        let deadline = Instant::now() + 6 * WAIT;
        loop {
            let status = wait_for(c, |_| true);
            if matches!(state_of(&status), State::Done { .. }) {
                assert_eq!(
                    state_of(&status),
                    State::Done {
                        result: JobResult::Completed
                    }
                );
                break;
            }
            assert!(Instant::now() < deadline, "the laser job did not finish");
        }
        assert_eq!(sent(&pty.grbl)[from..].to_vec(), expected(GOLDEN));
    });
}

#[test]
fn s4_c13_a_controller_that_reports_no_s_maximum_refuses_the_laser_job() {
    connected_with_settings(false, &[(22, "0"), (30, "0"), (32, "1")], |c, pty, _| {
        store_fluidnc(c);
        let before = sent(&pty.grbl).len();
        let refused = c
            .send_file_text("raster.ngc", JOB, Instant::now() + WAIT)
            .unwrap_err();
        let words = format!("{refused:?}");
        assert!(
            matches!(refused, SendError::RejectedSaying(..)) || words.contains("S maximum"),
            "{words}"
        );
        assert!(
            words.contains("The controller reports no S maximum"),
            "{words}"
        );
        assert_eq!(sent(&pty.grbl).len(), before, "no byte reached the machine");
    });
}
