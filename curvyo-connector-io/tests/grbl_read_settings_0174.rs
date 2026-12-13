//! `specs/0174` criteria 6, 25, 28 to 30: the connector reads the controller's settings with a
//! fresh `$$`, from two golden transcripts and from the virtual GRBL over a pty.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use common::virtual_pty::connected;
use common::{WAIT, state_of, wait_state};
use curvyo_connector_core::{ErrorCode, JobKind, Message, State};
use curvyo_connector_io::grbl::reply::{Reply, parse};
use curvyo_connector_io::grbl::settings::Settings;
use curvyo_connector_io::job_send::SendError;

fn wire_of(transcript: &str) -> String {
    let mut settings = Settings::default();
    let mut ok = false;
    for line in transcript.lines().filter(|l| !l.starts_with(';')) {
        match parse(line) {
            Reply::Setting(n, v) => settings.set(n, &v),
            Reply::Ok => ok = true,
            _ => {}
        }
    }
    assert!(ok, "the transcript ends in ok");
    serde_json::to_string(&settings.to_wire()).unwrap()
}

/// Criteria 6 and 25: the Ortur's rates and accelerations, a GRBL 1.1 answer without the Z
/// values; an axis the controller does not list is absent, never zero.
#[test]
fn the_two_golden_transcripts_parse_to_their_settings() {
    for name in ["ortur_lm3_grblhal", "grbl_11_two_axis"] {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/grbl_settings/");
        let text = std::fs::read_to_string(format!("{dir}{name}.txt")).unwrap();
        let want = std::fs::read_to_string(format!("{dir}{name}.json")).unwrap();
        assert_eq!(wire_of(&text), want.trim(), "{name}");
    }
}

fn read(c: &mut curvyo_connector_io::client::Connection) -> Message {
    c.send(&Message::ReadSettings).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(deadline).unwrap();
        if matches!(m, Message::SettingsRead { .. } | Message::Error { .. }) {
            return m;
        }
    }
}

/// Criterion 29 and 6: every press is a fresh `$$`; the new value of `$121` shows the next time.
#[test]
fn every_read_is_a_fresh_dollar_dollar_over_the_virtual_grbl() {
    connected(false, |c, grbl, _| {
        grbl.lock()
            .unwrap()
            .receive(b"$110=20040\n$111=20040\n$120=2000\n$121=1800\n");
        std::thread::sleep(Duration::from_millis(100));
        let Message::SettingsRead { settings, .. } = read(c) else {
            panic!("not read");
        };
        let json = serde_json::to_value(&settings).unwrap();
        assert_eq!(json["rapid"]["x"], 20040.0);
        assert_eq!(json["acceleration"]["y"], 1800.0);
        grbl.lock().unwrap().receive(b"$121=1500\n");
        std::thread::sleep(Duration::from_millis(100));
        let Message::SettingsRead { settings, .. } = read(c) else {
            panic!("not read");
        };
        let json = serde_json::to_value(&settings).unwrap();
        assert_eq!(json["acceleration"]["y"], 1500.0, "fresh, never cached");
    });
}

/// Criterion 28: refused while a job runs, with `WrongState`.
#[test]
fn a_read_is_refused_while_a_job_runs() {
    connected(false, |c, grbl, _| {
        // The virtual GRBL starts with laser mode off; the read of an earlier press shows it on.
        grbl.lock().unwrap().receive(b"$32=1\n");
        std::thread::sleep(Duration::from_millis(100));
        let first = read(c);
        assert!(matches!(first, Message::SettingsRead { .. }), "{first:?}");
        let mut text = String::from("G21\nG90\nM4 S0\n");
        for i in 0..400 {
            let _ = writeln!(text, "G1 X{} Y0 F300 S100", i % 40);
        }
        let job = c
            .send_job("slow.gcode", &text, Instant::now() + WAIT)
            .map_err(|e: SendError| format!("{e:?}"))
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        wait_state(c, State::Running);
        let Message::Error { code, message } = read(c) else {
            panic!("a job runs");
        };
        assert_eq!(code, ErrorCode::WrongState);
        assert!(message.contains("A job is running"), "{message}");
        c.send(&Message::Stop).unwrap();
        let _ = (state_of, JobKind::Job);
    });
}

/// Criterion 7: a controller without `$` settings answers `NotAvailable` and keeps the link.
#[test]
fn the_fake_controller_has_no_settings_to_read() {
    let rig = common::rig(20);
    let record = rig.pair("Laptop");
    let (mut c, _) = rig.open(&record);
    let Message::Error { code, .. } = read(&mut c) else {
        panic!("an error");
    };
    assert_eq!(code, ErrorCode::NotAvailable);
    c.send(&Message::GetStatus).unwrap();
    assert!(matches!(
        c.recv_message(Instant::now() + WAIT).unwrap(),
        Message::Status { .. } | Message::JobList { .. }
    ));
}
