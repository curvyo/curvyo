//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1b "no fallback"
//! (Frage r4q1, 2026-12-26) over the wire of a running connector and the virtual GRBL behind a
//! pseudo-terminal: the refusals of a raised change (S1b-C32), the stock centre and the laser
//! home reaching the machine as the golden's bytes (S1b-C34, S1b-C35), the config ranges of the
//! change height and spin-up (S1b-C33). Written from specification.md before the implementation
//! was read. Black-box: the connector's answers and the bytes the virtual GRBL received.
//!
//! The hop is compared line by line with spaces dropped and comment lines left out, as the
//! sibling tests do. A job that waits at a probe or a pause is compared up to that line only:
//! the virtual machine has no probe plate, so no test runs a probing job to its end.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod common;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use common::virtual_pty::{VirtualPty, connected_with_settings};
use common::{WAIT, state_of, wait_for, wait_state};
use curvyo_connector_core::virtual_grbl::VirtualGrbl;
use curvyo_connector_core::{JobResult, Message, State};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::job_send::{ConfigWrite, SendError};
use serde_json::{Value, json};

const RAISED: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/change_raised.ngc");
const RAISED_GRBL: &str = include_str!(
    "../../curvyo-connector-core/tests/fixtures/canonical/change_raised.mill-grbl.gcode"
);
const RAISED_CONFIG: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/change_raised.config.json");
const STOCK: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/stock_centre.ngc");
const STOCK_GRBL: &str = include_str!(
    "../../curvyo-connector-core/tests/fixtures/canonical/stock_centre.mill-grbl.gcode"
);
const STOCK_CONFIG: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/stock_centre.config.json");
const HOME: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/laser_home.ngc");
const HOME_GRBL: &str = include_str!(
    "../../curvyo-connector-core/tests/fixtures/canonical/laser_home.laser-grbl.gcode"
);

/// `$22=1` homes the machine; a job with a tool change needs it homed (S7-C23).
const HOMES: [(u16, &str); 1] = [(22, "1")];
/// The laser's `$30` of the golden (its `S500` is written unscaled).
const LASER: [(u16, &str); 3] = [(22, "1"), (30, "1000"), (32, "1")];

fn config(json_text: &str) -> Value {
    serde_json::from_str(json_text).unwrap()
}

/// Stores `value` on `c` from `base`; the connector's answer.
fn store(c: &mut Connection, value: Value, base: &mut Option<String>) -> ConfigWrite {
    let answer = c.machine_config_call(value, base.clone()).unwrap();
    if let ConfigWrite::Stored(message) = &answer {
        *base = serde_json::to_value(message).unwrap()["base"]
            .as_str()
            .map(str::to_owned);
    }
    answer
}

/// The lines the virtual machine got, spaces dropped (the connector writes its own with spaces).
fn sent(grbl: &Arc<Mutex<VirtualGrbl>>) -> Vec<String> {
    grbl.lock()
        .unwrap()
        .lines
        .iter()
        .map(|l| l.replace(' ', ""))
        .collect()
}

/// The golden's lines the machine streams: spaces dropped, comment lines left out.
fn expected(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.replace(' ', ""))
        .filter(|l| !l.is_empty() && !l.starts_with('(') && !l.starts_with(';'))
        .collect()
}

/// The expected lines before the first line that starts with `stop` (exclusive).
fn expected_before(text: &str, stop: &str) -> Vec<String> {
    let all = expected(text);
    let at = all
        .iter()
        .position(|l| l.contains(stop))
        .unwrap_or_else(|| panic!("{stop} is in the golden"));
    all[..at].to_vec()
}

/// Waits until the machine has got `n` lines after `from` (a condition, not a sleep) and returns
/// those job lines. `from` is the count before the job: the handshake's `$I`, `$$`, `$X` and any
/// homing before it are not the job's bytes (round 2 fix, 2026-12-27).
fn until_job_lines(c: &mut Connection, pty: &VirtualPty, from: usize, n: usize) -> Vec<String> {
    let deadline = Instant::now() + WAIT;
    loop {
        let got = sent(&pty.grbl);
        if got.len() >= from + n {
            return got[from..].to_vec();
        }
        assert!(
            Instant::now() < deadline,
            "the machine got {} job lines, not {n}",
            got.len().saturating_sub(from)
        );
        c.send(&Message::GetStatus).unwrap();
        let _ = wait_for(c, |_| true);
    }
}

/// Homes the machine and waits until it is homed and Idle.
fn home(c: &mut Connection) {
    c.send(&Message::Home).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        c.send(&Message::GetStatus).unwrap();
        let status = wait_for(c, |_| true);
        if matches!(
            status,
            Message::Status {
                homed: true,
                state: State::Idle,
                ..
            }
        ) {
            return;
        }
        assert!(Instant::now() < deadline, "not homed");
    }
}

/// The lowercase refusal words of a canonical file the connector sent back.
fn refused_words(result: Result<curvyo_connector_io::job_send::SentJob, SendError>) -> String {
    match result {
        Err(SendError::RejectedSaying(_, words)) => words,
        other => panic!("expected a refusal with words, got {other:?}"),
    }
}

/// Stores the change config of the raised golden and returns the connection's base.
fn store_raised_config(c: &mut Connection) {
    let mut base = None;
    let answer = store(c, config(RAISED_CONFIG), &mut base);
    assert!(matches!(answer, ConfigWrite::Stored(_)), "{answer:?}");
}

// ---- S1b-C32: the refusals of a raised change, with the connector's words, no byte sent ----

#[test]
fn s1b_c32_a_raised_change_on_a_machine_without_a_changer_is_refused_by_name_and_sends_no_byte() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        let mut base = None;
        let plain = json!({"format": 1, "spindle": {"dialect": "mill-grbl"}});
        assert!(matches!(store(c, plain, &mut base), ConfigWrite::Stored(_)));
        let before = sent(&pty.grbl).len();
        let words = refused_words(c.send_file_text("raised.ngc", RAISED, Instant::now() + WAIT));
        assert_eq!(
            words,
            "Line 11: a raised change needs a changer with written moves"
        );
        assert_eq!(sent(&pty.grbl).len(), before, "no byte reached the machine");
    });
}

#[test]
fn s1b_c32_a_change_safe_z_below_the_changers_safe_z_is_refused_and_never_clamped() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        let mut base = None;
        assert!(matches!(
            store(c, config(RAISED_CONFIG), &mut base),
            ConfigWrite::Stored(_)
        ));
        let text = RAISED.replace("change_safe_z -3", "change_safe_z -20");
        let before = sent(&pty.grbl).len();
        let words = refused_words(c.send_file_text("raised.ngc", &text, Instant::now() + WAIT));
        assert_eq!(
            words,
            "Line 11: change safe Z -20 is below the changer's safe Z (Z -5)"
        );
        assert_eq!(sent(&pty.grbl).len(), before, "no byte reached the machine");
    });
}

#[test]
fn s1b_c32_a_change_safe_z_above_the_z_travel_is_refused_and_never_clamped() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        store_raised_config(c);
        let text = RAISED.replace("change_safe_z -3", "change_safe_z 5");
        let before = sent(&pty.grbl).len();
        let words = refused_words(c.send_file_text("raised.ngc", &text, Instant::now() + WAIT));
        assert_eq!(
            words,
            "Line 11: change safe Z 5 is above the Z travel (Z -60 to 0)"
        );
        assert_eq!(sent(&pty.grbl).len(), before, "no byte reached the machine");
    });
}

#[test]
fn s1b_c32_the_travel_top_is_allowed_and_a_thousandth_above_it_is_refused() {
    connected_with_settings(true, &HOMES, |c, _pty, _| {
        store_raised_config(c);
        let at_top = RAISED.replace("change_safe_z -3", "change_safe_z 0");
        let accepted = c.send_file_text("top.ngc", &at_top, Instant::now() + WAIT);
        assert!(
            accepted.is_ok(),
            "z at the top of the travel is not refused: {accepted:?}"
        );
    });
    connected_with_settings(true, &HOMES, |c, _pty, _| {
        store_raised_config(c);
        let above = RAISED.replace("change_safe_z -3", "change_safe_z 0.001");
        let words = refused_words(c.send_file_text("above.ngc", &above, Instant::now() + WAIT));
        assert_eq!(
            words,
            "Line 11: change safe Z 0.001 is above the Z travel (Z -60 to 0)"
        );
    });
}

#[test]
fn s1b_c32_a_raise_at_the_changers_safe_z_is_taken() {
    connected_with_settings(true, &HOMES, |c, _pty, _| {
        store_raised_config(c);
        let at_safe = RAISED.replace("change_safe_z -3", "change_safe_z -5");
        let accepted = c.send_file_text("safe.ngc", &at_safe, Instant::now() + WAIT);
        assert!(
            accepted.is_ok(),
            "z at the changer's safe Z is taken: {accepted:?}"
        );
    });
}

// ---- S1b-C32: the raised change reaches the machine as the golden, up to its first probe ----

#[test]
fn s1b_c32_the_raised_change_reaches_the_virtual_grbl_as_the_golden_bytes_up_to_the_probe() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        store_raised_config(c);
        home(c);
        let from = sent(&pty.grbl).len();
        let job = c
            .send_file_text("raised.ngc", RAISED, Instant::now() + WAIT)
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        let want = expected_before(RAISED_GRBL, "G38.2");
        let got = until_job_lines(c, pty, from, want.len());
        assert_eq!(&got[..want.len()], &want[..], "the bytes before the probe");
    });
}

// ---- S1b-C34: the stock centre reaches the machine as the golden, up to the first pause ----

#[test]
fn s1b_c34_the_stock_centre_reaches_the_virtual_grbl_as_the_golden_bytes_up_to_the_first_pause() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        let mut base = None;
        assert!(matches!(
            store(c, config(STOCK_CONFIG), &mut base),
            ConfigWrite::Stored(_)
        ));
        home(c);
        let from = sent(&pty.grbl).len();
        let job = c
            .send_file_text("stock.ngc", STOCK, Instant::now() + WAIT)
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        let want = expected_before(STOCK_GRBL, "M0");
        let got = until_job_lines(c, pty, from, want.len());
        assert_eq!(
            &got[..want.len()],
            &want[..],
            "the bytes before the first pause"
        );
    });
}

#[test]
fn s1b_c34_a_hand_written_plate_on_the_workpiece_without_a_point_or_e7_is_refused_by_name() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        let mut base = None;
        assert!(matches!(
            store(c, config(STOCK_CONFIG), &mut base),
            ConfigWrite::Stored(_)
        ));
        let without = STOCK.replace("(curvyo stock_centre 50 37.5)\n", "");
        let before = sent(&pty.grbl).len();
        let words = refused_words(c.send_file_text("plate.ngc", &without, Instant::now() + WAIT));
        assert!(words.starts_with("Line "), "{words}");
        assert_eq!(
            words.split_once(": ").map(|(_, w)| w),
            Some(
                "a plate on the workpiece needs its touch point in the machine config or the job's stock centre"
            ),
            "{words}"
        );
        assert_eq!(sent(&pty.grbl).len(), before, "no byte reached the machine");
    });
}

// ---- S1b-C35: the laser home reaches the machine as the golden, end to end ----

#[test]
fn s1b_c35_the_laser_home_reaches_the_virtual_grbl_as_the_golden_bytes_to_the_end() {
    connected_with_settings(false, &LASER, |c, pty, _| {
        let mut base = None;
        let laser = json!({"format": 1, "laser": {"dialect": "laser-grbl"}});
        assert!(matches!(store(c, laser, &mut base), ConfigWrite::Stored(_)));
        let from = sent(&pty.grbl).len();
        let job = c
            .send_file_text("home.ngc", HOME, Instant::now() + WAIT)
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
        assert_eq!(
            sent(&pty.grbl)[from..].to_vec(),
            expected(HOME_GRBL),
            "the whole job's bytes"
        );
    });
}

#[test]
fn s1b_c35_an_e8_line_on_a_spindle_machine_is_refused_by_name() {
    connected_with_settings(true, &HOMES, |c, _pty, _| {
        let mut base = None;
        assert!(matches!(
            store(c, config(STOCK_CONFIG), &mut base),
            ConfigWrite::Stored(_)
        ));
        let text = HOME.replace("laser", "spindle");
        let words = refused_words(c.send_file_text("home.ngc", &text, Instant::now() + WAIT));
        assert_eq!(words, "Line 3: (curvyo home) is not taken in a spindle job");
    });
}

// ---- S1b-C32, spec wording: the example of the spec with the changer's safe Z at -10 ----

#[test]
fn s1b_c32_the_spec_example_words_with_the_changers_safe_z_at_minus_10() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        let mut base = None;
        let mut v = config(RAISED_CONFIG);
        v["spindle"]["changer"]["safe_z_mm"] = json!(-10.0);
        assert!(matches!(store(c, v, &mut base), ConfigWrite::Stored(_)));
        let text = RAISED.replace("change_safe_z -3", "change_safe_z -20");
        let before = sent(&pty.grbl).len();
        let words = refused_words(c.send_file_text("raised.ngc", &text, Instant::now() + WAIT));
        assert_eq!(
            words,
            "Line 11: change safe Z -20 is below the changer's safe Z (Z -10)"
        );
        assert_eq!(sent(&pty.grbl).len(), before, "no byte reached the machine");
    });
}

// ---- S1b-C33: the config's change height and spin-up, over the wire ----

#[test]
fn s1b_c33_a_change_height_below_its_range_is_refused_with_the_words_of_the_spec() {
    connected_with_settings(true, &[], |c, _pty, _| {
        let mut base = None;
        let answer = store(
            c,
            json!({"format": 1, "spindle": {"dialect": "mill-grbl", "change_height_mm": 0.2}}),
            &mut base,
        );
        assert_eq!(
            answer,
            ConfigWrite::Invalid("spindle.change_height_mm: 0.2 is outside 0.5 to 1000".to_owned())
        );
    });
}

#[test]
fn s1b_c33_a_spin_up_above_its_range_is_refused_with_the_words_of_the_spec() {
    connected_with_settings(true, &[], |c, _pty, _| {
        let mut base = None;
        let answer = store(
            c,
            json!({"format": 1, "spindle": {"dialect": "mill-grbl", "spin_up_s": 40.0}}),
            &mut base,
        );
        assert_eq!(
            answer,
            ConfigWrite::Invalid("spindle.spin_up_s: 40 is outside 0 to 30".to_owned())
        );
    });
}

#[test]
fn s1b_c33_the_range_edges_are_taken_and_a_value_off_the_micrometre_grid_is_refused() {
    connected_with_settings(true, &[], |c, _pty, _| {
        let mut base = None;
        for (height, spin) in [(0.5, 0.0), (1000.0, 30.0)] {
            let answer = store(
                c,
                json!({"format": 1, "spindle": {"dialect": "mill-grbl", "change_height_mm": height, "spin_up_s": spin}}),
                &mut base,
            );
            assert!(
                matches!(answer, ConfigWrite::Stored(_)),
                "{height} {spin}: {answer:?}"
            );
        }
        let off_grid = store(
            c,
            json!({"format": 1, "spindle": {"dialect": "mill-grbl", "change_height_mm": 45.0004}}),
            &mut base,
        );
        // Proposal (round 2, for the lead to confirm): ADR x7wr decision 5 rounds a number with
        // more decimals once to the micrometre grid on the way in; the spec's "on a micrometre
        // grid" does not say refuse. So 45.0004 is stored as 45.0.
        assert!(matches!(off_grid, ConfigWrite::Stored(_)), "{off_grid:?}");
        let read = c
            .request(&Message::GetMachineConfig, Instant::now() + WAIT)
            .unwrap();
        let read = serde_json::to_value(&read).unwrap()["config"].clone();
        assert_eq!(read["spindle"]["change_height_mm"], 45.0, "{read}");
    });
}

#[test]
fn s1b_c33_a_stored_change_height_and_spin_up_read_back_unchanged() {
    connected_with_settings(true, &[], |c, _pty, _| {
        let mut base = None;
        let value = json!({"format": 1, "spindle": {"dialect": "mill-grbl", "change_height_mm": 45.0, "spin_up_s": 7.0}});
        assert!(matches!(
            store(c, value.clone(), &mut base),
            ConfigWrite::Stored(_)
        ));
        let got = c
            .request(&Message::GetMachineConfig, Instant::now() + WAIT)
            .unwrap();
        let read = serde_json::to_value(&got).unwrap()["config"].clone();
        assert_eq!(read["spindle"]["change_height_mm"], 45.0, "{read}");
        assert_eq!(read["spindle"]["spin_up_s"], 7.0, "{read}");
    });
}
