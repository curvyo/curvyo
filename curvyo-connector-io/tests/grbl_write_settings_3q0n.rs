//! `specs/3q0n` slice 1 (ADR fv64), S1-C6 to S1-C9 and S1-C14: the connector writes the
//! controller's settings through the virtual GRBL behind a pty, and the recording of every byte
//! it sent tells what went out. Waiting is by message, never by sleep.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::fmt::Write as _;
use std::time::Instant;

use common::virtual_pty::{VirtualPty, connected_with};
use common::{WAIT, wait_state};
use curvyo_connector_core::{
    ErrorCode, Message, SettingKey, SettingText, SettingWrite, State, WriteOutcome, WriteValue,
};
use curvyo_connector_io::client::Connection;

fn row(key: &str, value: &str) -> SettingWrite {
    SettingWrite {
        key: key.parse().unwrap(),
        value: WriteValue::new(value).unwrap(),
        base: None,
    }
}

fn answer(c: &mut Connection, request: &Message) -> Message {
    c.send(request).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(deadline).unwrap();
        if matches!(
            m,
            Message::SettingsRead { .. } | Message::SettingsWritten { .. } | Message::Error { .. }
        ) {
            return m;
        }
    }
}

fn write(c: &mut Connection, rows: Vec<SettingWrite>) -> Message {
    answer(
        c,
        &Message::WriteSettings {
            rows,
            reason: None,
            file_base: None,
        },
    )
}

/// The virtual GRBL starts with laser mode off; the connector writes it on, as a maker would.
fn laser_mode_on(c: &mut Connection) {
    let Message::SettingsWritten { results, .. } = write(c, vec![row("$32", "1")]) else {
        panic!("not written");
    };
    assert_eq!(results[0].outcome, WriteOutcome::Written);
}

fn sent(pty: &VirtualPty) -> String {
    String::from_utf8_lossy(&pty.received.lock().unwrap()).into_owned()
}

fn value(table: &curvyo_connector_core::SettingsTable, n: u16) -> String {
    table.get(&SettingKey::of(n)).unwrap().to_string()
}

/// S1-C6: exactly one `$<n>=<v>` per changed row, each answered, a result per row, and the table
/// after the writes; a row that already holds its value is `Unchanged` and nothing is sent for it.
#[test]
fn s1_c06_the_connector_sends_exactly_the_changed_rows() {
    connected_with(false, |c, pty, _| {
        let Message::SettingsRead { table, .. } = answer(c, &Message::ReadSettings) else {
            panic!("not read");
        };
        let already = value(&table, 112);
        let Message::SettingsWritten { results, table, .. } = write(
            c,
            vec![
                row("$110", "5000"),
                row("$112", &already),
                row("$111", "4000.5"),
            ],
        ) else {
            panic!("not written");
        };
        let outcomes: Vec<_> = results
            .iter()
            .map(|r| (r.key.to_string(), &r.outcome))
            .collect();
        assert_eq!(
            outcomes,
            [
                ("$110".to_owned(), &WriteOutcome::Written),
                ("$112".to_owned(), &WriteOutcome::Unchanged),
                ("$111".to_owned(), &WriteOutcome::Written),
            ]
        );
        assert_eq!(value(&table, 110), "5000.000");
        assert_eq!(value(&table, 111), "4000.500");
        let bytes = sent(pty);
        let lines: Vec<&str> = bytes.lines().filter(|l| l.contains('=')).collect();
        assert_eq!(lines, ["$110=5000", "$111=4000.5"]);
    });
}

/// S1-C7: `error:3` for one row shows the controller's words, the rows after it are `NotSent`
/// and nothing further goes to the controller.
#[test]
fn s1_c07_a_refusal_stops_the_write_with_the_controllers_words() {
    connected_with(false, |c, pty, _| {
        let Message::SettingsWritten { results, table, .. } = write(
            c,
            vec![row("$110", "700"), row("$999", "1"), row("$111", "800")],
        ) else {
            panic!("not written");
        };
        assert_eq!(results[0].outcome, WriteOutcome::Written);
        let WriteOutcome::Refused { text } = &results[1].outcome else {
            panic!("{results:?}");
        };
        assert!(text.starts_with("error:3"), "{text}");
        assert_eq!(results[2].outcome, WriteOutcome::NotSent);
        assert_eq!(value(&table, 110), "700.000", "the first row stays written");
        assert!(!sent(pty).contains("$111="), "nothing after the refusal");
    });
}

/// S1-C8: a write is refused with `WrongState` and the cause in words while a job runs, and
/// nothing is sent.
#[test]
fn s1_c08_a_write_is_refused_while_a_job_runs() {
    connected_with(false, |c, pty, _| {
        laser_mode_on(c);
        let mut text = String::from("G21\nG90\nM4 S0\n");
        for i in 0..400 {
            let _ = writeln!(text, "G1 X{} Y0 F300 S100", i % 40);
        }
        let job = c
            .send_job("slow.gcode", &text, Instant::now() + WAIT)
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        wait_state(c, State::Running);
        let Message::Error { code, message } = write(c, vec![row("$110", "700")]) else {
            panic!("a job runs");
        };
        assert_eq!(code, ErrorCode::WrongState);
        assert!(message.contains("A job is running"), "{message}");
        assert!(!sent(pty).contains("$110="));
        c.send(&Message::Stop).unwrap();
    });
}

/// S1-C9: reading, rereading and a second connection write nothing: no `=` leaves the connector.
#[test]
fn s1_c09_nothing_is_written_until_a_write_arrives() {
    connected_with(false, |c, pty, _| {
        for _ in 0..3 {
            assert!(matches!(
                answer(c, &Message::ReadSettings),
                Message::SettingsRead { .. }
            ));
        }
        assert!(!sent(pty).contains('='), "{}", sent(pty));
    });
}

/// S1-C14: one `admin.log` line per taken row with client, number, old and new value; a refused
/// row writes none.
#[test]
fn s1_c14_every_taken_row_is_one_admin_log_line() {
    connected_with(false, |c, _, state| {
        let Message::SettingsWritten { .. } = write(c, vec![row("$110", "5000"), row("$999", "1")])
        else {
            panic!("not written");
        };
        let log = std::fs::read_to_string(state.join("admin.log"))
            .map(|t| curvyo_connector_core::log_chain::entries(&t))
            .unwrap();
        let lines: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("setting-written"))
            .collect();
        assert_eq!(lines.len(), 1, "{log}");
        let fields: Vec<&str> = lines[0].split('\t').collect();
        assert_eq!(
            &fields[1..],
            ["setting-written", "Laptop", "$110", "500.000 -> 5000"]
        );
    });
}

/// S1-C13 (connector side, foreground mode: no owners): a row whose `base` no longer holds is
/// `Changed` and not sent.
#[test]
fn s1_c06_a_row_whose_base_changed_is_not_sent() {
    connected_with(false, |c, pty, _| {
        let mut stale = row("$110", "700");
        stale.base = Some(SettingText::new("123.000").unwrap());
        let Message::SettingsWritten { results, .. } = write(c, vec![stale]) else {
            panic!("not written");
        };
        assert_eq!(results[0].outcome, WriteOutcome::Changed);
        assert!(!sent(pty).contains("$110="));
    });
}

/// ADR fv64 Risk (Ready): a `$32=0` written while a job is Ready reaches the job's own checks, so
/// the Start that follows is refused.
#[test]
fn s1_c06_a_laser_mode_written_in_ready_stops_the_start() {
    connected_with(false, |c, pty, _| {
        laser_mode_on(c);
        let job = c
            .send_job(
                "a.gcode",
                "G21\nG90\nM4 S0\nG1 X5 F300 S100\nM5\n",
                Instant::now() + WAIT,
            )
            .unwrap();
        wait_state(c, State::Ready);
        let Message::SettingsWritten { results, .. } = write(c, vec![row("$32", "0")]) else {
            panic!("not written");
        };
        assert_eq!(results[0].outcome, WriteOutcome::Written);
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        wait_state(
            c,
            State::Done {
                result: curvyo_connector_core::JobResult::Failed,
            },
        );
        assert!(!sent(pty).contains("G1 X5"), "no job line went out");
    });
}

/// ADR fv64 Risk (`$10`, `$13`): every value of the status report mask and the inch switch is
/// taken, and the next read still parses (the status keeps flowing, `$$` still answers).
#[test]
fn s1_c06_status_masks_and_inches_do_not_break_the_connector() {
    connected_with(false, |c, _, _| {
        for (key, value) in [
            ("$10", "0"),
            ("$10", "3"),
            ("$10", "255"),
            ("$13", "1"),
            ("$13", "0"),
            ("$10", "1"),
        ] {
            let Message::SettingsWritten { results, .. } = write(c, vec![row(key, value)]) else {
                panic!("not written");
            };
            assert!(results[0].outcome.is_done(), "{key}={value}: {results:?}");
            assert!(matches!(
                answer(c, &Message::ReadSettings),
                Message::SettingsRead { .. }
            ));
        }
        c.send(&Message::GetStatus).unwrap();
        wait_state(c, State::Idle);
    });
}
