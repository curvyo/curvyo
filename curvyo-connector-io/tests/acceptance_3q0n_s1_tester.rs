//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 1 written by the tester from the
//! criteria alone (S1-C6 to S1-C9, S1-C13, S1-C14, S1-C19): the connector against the virtual
//! GRBL, whose every received byte is kept. Waiting is by message or condition, never by a timed
//! sleep.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::fmt::Write as _;
use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::virtual_pty::connected_with;
use common::{WAIT, service, wait_state};
use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    ConnectorConfig, ControllerConfig, ErrorCode, Message, Role, SettingKey, SettingText,
    SettingWrite, SettingsTable, State, WriteOutcome, WriteValue,
};
use curvyo_connector_io::client::Connection;

fn row(n: u16, value: &str, base: Option<&str>) -> SettingWrite {
    SettingWrite {
        key: SettingKey::of(n),
        value: WriteValue::new(value).unwrap(),
        base: base.map(|b| SettingText::new(b).unwrap()),
    }
}

fn answer(c: &mut Connection, message: &Message) -> Message {
    c.send(message).unwrap();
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

fn read(c: &mut Connection) -> SettingsTable {
    match answer(c, &Message::ReadSettings) {
        Message::SettingsRead { table, .. } => table,
        other => panic!("not read: {other:?}"),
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

fn written(m: Message) -> (Vec<(String, WriteOutcome)>, SettingsTable) {
    let Message::SettingsWritten { results, table, .. } = m else {
        panic!("not written: {m:?}")
    };
    (
        results
            .into_iter()
            .map(|r| (r.key.to_string(), r.outcome))
            .collect(),
        table,
    )
}

fn value(t: &SettingsTable, n: u16) -> String {
    t.get(&SettingKey::of(n)).unwrap().to_string()
}

/// The `$n=v` lines the machine received, in order.
fn writes(received: &Mutex<Vec<u8>>) -> Vec<String> {
    String::from_utf8_lossy(&received.lock().unwrap())
        .lines()
        .filter(|l| l.contains('='))
        .map(str::to_owned)
        .collect()
}

fn until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::yield_now();
    }
}

const LONG_JOB_LINES: usize = 400;

fn long_job() -> String {
    let mut text = String::from("G21\nG90\nM4 S0\n");
    for i in 0..LONG_JOB_LINES {
        let _ = writeln!(text, "G1 X{} Y0 F300 S100", i % 40);
    }
    text
}

/// S1-C9: opening the pane (a Read), reconnecting and editing a cell write nothing.
#[test]
fn s1_c9_reading_sends_no_setting_line() {
    connected_with(false, |c, pty, _| {
        let first = read(c);
        assert!(first.len() > 10);
        let again = read(c);
        assert_eq!(first, again);
        assert!(
            writes(&pty.received).is_empty(),
            "{:?}",
            writes(&pty.received)
        );
        // The `$$` itself went out (a fresh read each time).
        let sent = String::from_utf8_lossy(&pty.received.lock().unwrap()).into_owned();
        assert!(sent.matches("$$").count() >= 2, "{sent:?}");
    });
}

/// S1-C6: one `$n=v` per changed row, in the request's order, and the answer's table is fresh.
#[test]
fn s1_c6_only_the_differing_rows_are_written_and_the_table_is_fresh() {
    connected_with(false, |c, pty, _| {
        let table = read(c);
        let same_110 = value(&table, 112);
        let rows = vec![
            row(110, "700", None),
            row(112, &same_110, None),
            row(11, "0.01", None), // 0.010 on the controller: the same within the tolerance
            row(111, "800", Some(&value(&table, 111))),
        ];
        let (results, fresh) = written(write(c, rows));
        assert_eq!(
            results,
            [
                ("$110".to_owned(), WriteOutcome::Written),
                ("$112".to_owned(), WriteOutcome::Unchanged),
                ("$11".to_owned(), WriteOutcome::Unchanged),
                ("$111".to_owned(), WriteOutcome::Written),
            ]
        );
        assert_eq!(writes(&pty.received), ["$110=700", "$111=800"]);
        assert_eq!(value(&fresh, 110), "700.000");
        assert_eq!(value(&fresh, 111), "800.000");
        assert_eq!(
            fresh,
            read(c),
            "the table of the answer is what the controller prints now"
        );
    });
}

/// S1-C6: a write of nothing that differs sends nothing at all.
#[test]
fn s1_c6_a_write_that_changes_nothing_sends_nothing() {
    connected_with(false, |c, pty, _| {
        let table = read(c);
        let rows = vec![row(110, &value(&table, 110), None)];
        let (results, _) = written(write(c, rows));
        assert_eq!(results, [("$110".to_owned(), WriteOutcome::Unchanged)]);
        let (results, _) = written(write(c, Vec::new()));
        assert!(results.is_empty(), "settings check");
        assert!(writes(&pty.received).is_empty(), "settings check");
    });
}

/// S1-C7: `error:3` at the second row: the row carries the controller's words, the third is not
/// sent, the first stays written, and the status of the link is fine afterwards.
#[test]
fn s1_c7_the_first_refusal_stops_the_write() {
    connected_with(false, |c, pty, _| {
        let (results, fresh) = written(write(
            c,
            vec![
                row(110, "700", None),
                row(9999, "1", None), // GRBL has no such setting: error:3
                row(111, "800", None),
            ],
        ));
        assert_eq!(results[0], ("$110".to_owned(), WriteOutcome::Written));
        let WriteOutcome::Refused { text } = &results[1].1 else {
            panic!("{results:?}")
        };
        assert!(text.contains('3'), "the controller's own words: {text:?}");
        assert_eq!(results[2], ("$111".to_owned(), WriteOutcome::NotSent));
        assert_eq!(writes(&pty.received), ["$110=700", "$9999=1"]);
        assert_eq!(value(&fresh, 110), "700.000");
        assert_eq!(value(&fresh, 111), "500.000", "not written");
        // The link and the controller are usable after a refusal.
        let (results, _) = written(write(c, vec![row(111, "810", None)]));
        assert_eq!(results[0].1, WriteOutcome::Written);
    });
}

/// S1-C6/S1-C7: the controller refusing the first row sends nothing after it either.
#[test]
fn s1_c7_a_refusal_in_the_first_row_leaves_the_rest_unsent() {
    connected_with(false, |c, pty, _| {
        // GRBL answers error:3 to a setting it does not have (a negative value of a known key
        // never gets this far: the connector refuses it first, slice 11 hardening).
        let (results, _) = written(write(
            c,
            vec![
                row(9999, "1", None),
                row(111, "800", None),
                row(112, "9", None),
            ],
        ));
        assert!(
            matches!(results[0].1, WriteOutcome::Refused { .. }),
            "{results:?}"
        );
        assert_eq!(results[1].1, WriteOutcome::NotSent);
        assert_eq!(results[2].1, WriteOutcome::NotSent);
        assert_eq!(writes(&pty.received), ["$9999=1"]);
    });
}

/// A stale base: the controller changed since the sender read, so nothing is sent for that row.
#[test]
fn s1_c6_a_row_whose_base_is_stale_is_not_sent() {
    connected_with(false, |c, pty, _| {
        let (results, _) = written(write(
            c,
            vec![row(110, "700", Some("123.000")), row(111, "800", None)],
        ));
        assert_eq!(results[0], ("$110".to_owned(), WriteOutcome::Changed));
        assert!(
            !writes(&pty.received).iter().any(|l| l.starts_with("$110=")),
            "{:?}",
            writes(&pty.received)
        );
        // A base the controller still holds, in another spelling, is not stale.
        let (results, _) = written(write(c, vec![row(110, "700", Some("500"))]));
        assert_eq!(results[0].1, WriteOutcome::Written, "{results:?}");
    });
}

/// A request that carries a key twice, or more than 200 rows, is refused whole.
#[test]
fn s1_c6_a_malformed_request_is_refused_before_any_byte() {
    connected_with(false, |c, pty, _| {
        let twice = write(c, vec![row(110, "700", None), row(110, "800", None)]);
        assert!(matches!(twice, Message::Error { .. }), "{twice:?}");
        let many = write(c, (0..201).map(|n| row(1000 + n, "1", None)).collect());
        assert!(matches!(many, Message::Error { .. }), "{many:?}");
        assert!(writes(&pty.received).is_empty(), "settings check");
        // The link survives.
        assert!(read(c).len() > 10);
    });
}

/// S1-C8: a running job refuses Read and Write with the cause in words; nothing is written.
#[test]
fn s1_c8_a_running_job_refuses_read_and_write() {
    connected_with(false, |c, pty, _| {
        // The virtual GRBL starts with laser mode off; the job needs it on, and the connector
        // learns it from a read.
        pty.grbl.lock().unwrap().receive(b"$32=1\n");
        // The direct `ok` of that line may still be on the wire and cut a first read short.
        until(|| match answer(c, &Message::ReadSettings) {
            Message::SettingsRead { table, .. } => value(&table, 32) == "1",
            _ => false,
        });
        let job = c
            .send_job("slow.gcode", &long_job(), Instant::now() + WAIT)
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        wait_state(c, State::Running);
        for m in [
            write(c, vec![row(110, "700", None)]),
            answer(c, &Message::ReadSettings),
        ] {
            let Message::Error { code, message } = m else {
                panic!("a job runs: {m:?}")
            };
            assert_eq!(code, ErrorCode::WrongState);
            assert!(message.contains("A job is running"), "{message}");
        }
        // Paused (a feed hold) refuses as well.
        c.send(&Message::Pause).unwrap();
        wait_state(c, State::Paused);
        let Message::Error { code, message } = write(c, vec![row(110, "700", None)]) else {
            panic!("a paused job")
        };
        assert_eq!(code, ErrorCode::WrongState);
        assert!(!message.is_empty(), "settings check");
        assert!(matches!(
            answer(c, &Message::ReadSettings),
            Message::Error {
                code: ErrorCode::WrongState,
                ..
            }
        ));
        c.send(&Message::Stop).unwrap();
        assert!(
            writes(&pty.received).is_empty(),
            "{:?}",
            writes(&pty.received)
        );
    });
}

/// S1-C8: Alarm. The criterion names "an Alarm that refuses `$` settings": the connector refuses a
/// write in Alarm with the cause in words and takes a read (GRBL answers `$$` in Alarm).
#[test]
fn s1_c8_alarm_refuses_a_write_and_names_the_cause() {
    connected_with(false, |c, pty, _| {
        {
            let mut grbl = pty.grbl.lock().unwrap();
            grbl.receive(b"$22=1\n$20=1\n");
        }
        pty.grbl.lock().unwrap().receive(b"G0 X-5000\nG0 X5000\n");
        until(|| pty.grbl.lock().unwrap().alarmed());
        wait_state(c, State::Alarm);
        let Message::Error { code, message } = write(c, vec![row(110, "700", None)]) else {
            panic!("a write in Alarm")
        };
        assert_eq!(code, ErrorCode::WrongState);
        assert!(message.contains("Alarm"), "{message}");
        assert!(writes(&pty.received).is_empty(), "settings check");
        // Read in Alarm: reported, not asserted either way by this test.
        let r = answer(c, &Message::ReadSettings);
        eprintln!(
            "S1-C8 note: Read in Alarm answers {}",
            match r {
                Message::SettingsRead { .. } => "SettingsRead".to_owned(),
                Message::Error { code, message } => format!("{code:?} {message}"),
                other => format!("{other:?}"),
            }
        );
    });
}

// ---------------------------------------------------------------------------------------------
// A connector as a service on the virtual GRBL behind TCP, with an owner and a member.

struct VirtualTcp {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl VirtualTcp {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let grbl = Arc::new(Mutex::new(VirtualGrbl::new(GrblSettings::default())));
        let received = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (rec, s) = (Arc::clone(&received), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::yield_now();
                    continue;
                };
                stream
                    .set_read_timeout(Some(Duration::from_millis(5)))
                    .unwrap();
                let mut buf = [0_u8; 512];
                while !s.load(Ordering::Relaxed) {
                    let n = match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(e)
                            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                        {
                            0
                        }
                        Err(_) => break,
                    };
                    rec.lock().unwrap().extend_from_slice(&buf[..n]);
                    let out = {
                        let mut g = grbl.lock().unwrap();
                        g.receive(&buf[..n]);
                        g.advance(0.2)
                    };
                    if !out.is_empty() && stream.write_all(&out).is_err() {
                        break;
                    }
                }
            }
        });
        Self {
            port,
            received,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for VirtualTcp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join().unwrap();
        }
    }
}

fn config(port: u16) -> ConnectorConfig {
    let mut config = service::fake_config(20);
    config.format = 3;
    config.machines[0].controller = ControllerConfig::GrblTcp {
        host: "127.0.0.1".into(),
        port: u32::from(port),
        spindle: false,
        homing_timeout_s: curvyo_connector_core::DEFAULT_HOMING_TIMEOUT_S,
    };
    config
}

fn idle(c: &mut Connection) {
    let deadline = Instant::now() + WAIT;
    loop {
        c.send(&Message::GetStatus).unwrap();
        if let Message::Status { state, .. } = c.recv_message(deadline).unwrap()
            && state == State::Idle
        {
            return;
        }
    }
}

struct Rig {
    svc: service::Service,
    tcp: VirtualTcp,
    owner: Connection,
    member: Connection,
}

fn rig() -> Rig {
    let tcp = VirtualTcp::start();
    let svc = service::service();
    let mut owner = svc.insecure();
    let Message::ConfigApplied { token: Some(_), .. } = svc.apply(&mut owner, config(tcp.port))
    else {
        panic!("not applied")
    };
    idle(&mut owner);
    let (_, mut member) = svc.pair(&mut owner, "Phone", Role::Member);
    idle(&mut member);
    Rig {
        svc,
        tcp,
        owner,
        member,
    }
}

/// S1-C13: a member's `WriteSettings` is `OwnerRequired`, nothing is sent, the table is as it was,
/// and no admin.log line is written; the member still reads.
#[test]
fn s1_c13_a_member_write_is_refused_without_a_byte_or_a_log_line() {
    let mut rig = rig();
    let before = read(&mut rig.owner);
    let m = write(&mut rig.member, vec![row(110, "700", None)]);
    let Message::Error { code, .. } = m else {
        panic!("{m:?}")
    };
    assert_eq!(code, ErrorCode::OwnerRequired);
    assert!(writes(&rig.tcp.received).is_empty(), "settings check");
    assert_eq!(read(&mut rig.owner), before);
    assert_eq!(read(&mut rig.member), before, "a member reads");
    let log = rig.svc.file("admin.log");
    assert!(!log.contains("$110"), "{log}");
    // The member's connection is still usable (no request waits for an owner).
    rig.member.send(&Message::GetStatus).unwrap();
}

/// S1-C14: one admin.log line per written row with client, number, old and new value; a refused
/// row and an unchanged row leave none.
#[test]
fn s1_c14_the_admin_log_has_one_line_per_written_row() {
    let mut rig = rig();
    let before = read(&mut rig.owner);
    let (results, _) = written(write(
        &mut rig.owner,
        vec![
            row(110, "700", None),
            row(112, &value(&before, 112), None),
            row(111, "800", None),
            row(9999, "1", None),
            row(120, "55", None),
        ],
    ));
    assert_eq!(results[0].1, WriteOutcome::Written);
    assert_eq!(results[1].1, WriteOutcome::Unchanged);
    assert!(matches!(results[3].1, WriteOutcome::Refused { .. }));
    assert_eq!(results[4].1, WriteOutcome::NotSent);
    until(|| rig.svc.file("admin.log").contains("$111"));
    let log = rig.svc.file("admin.log");
    let for_110: Vec<&str> = log.lines().filter(|l| l.contains("$110")).collect();
    assert_eq!(for_110.len(), 1, "{log}");
    let l = for_110[0];
    assert!(l.contains("curvyoctl@test"), "client named in {l}");
    assert!(l.contains(&value(&before, 110)), "old value in {l}");
    assert!(l.contains("700"), "new value in {l}");
    assert_eq!(
        log.lines().filter(|l| l.contains("$111")).count(),
        1,
        "{log}"
    );
    assert!(!log.contains("$112"), "unchanged row logged: {log}");
    assert!(!log.contains("$9999"), "refused row logged: {log}");
    assert!(!log.contains("$120"), "unsent row logged: {log}");
    // A refused whole request (a member's) adds nothing.
    let count = log.lines().count();
    let _ = write(&mut rig.member, vec![row(121, "9", None)]);
    assert_eq!(rig.svc.file("admin.log").lines().count(), count);
}
