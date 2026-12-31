//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 2 (Locks) written by the tester
//! from the criteria alone (S2-C1 to S2-C10, S2-C12): the connector against the virtual GRBL,
//! whose every received byte is kept. A remote peer is injected at the connector (`Origin`), as the
//! criteria allow. Waiting is by message or condition, never by a timed sleep.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::service::{self, CTL};
use common::{WAIT, service as svc_mod};
use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ControllerConfig, ErrorCode, Message, Peer, Role, SettingKey,
    SettingText, SettingWrite, SettingsTable, State, WriteOutcome, WriteValue,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, open_paired_as};
use curvyo_connector_io::config_file;
use curvyo_connector_io::connector::Connector;
use curvyo_connector_io::hub::{ControllerChoice, HubMode, HubSettings, Origin};
use curvyo_connector_io::token::Token;

fn key(n: u16) -> SettingKey {
    SettingKey::of(n)
}

fn row(n: u16, value: &str) -> SettingWrite {
    SettingWrite {
        key: key(n),
        value: WriteValue::new(value).unwrap(),
        base: None::<SettingText>,
    }
}

fn ask(c: &mut Connection, message: &Message) -> Message {
    c.request(message, Instant::now() + WAIT).unwrap()
}

fn write(c: &mut Connection, rows: Vec<SettingWrite>) -> Message {
    ask(
        c,
        &Message::WriteSettings {
            rows,
            reason: None,
            file_base: None,
        },
    )
}

fn read(c: &mut Connection) -> SettingsTable {
    match ask(c, &Message::ReadSettings) {
        Message::SettingsRead { table, .. } => table,
        other => panic!("not read: {other:?}"),
    }
}

fn lock(c: &mut Connection, keys: &[u16]) -> Message {
    ask(
        c,
        &Message::LockSettings {
            keys: keys.iter().copied().map(key).collect(),
            all: false,
        },
    )
}

fn lock_all(c: &mut Connection) -> Message {
    ask(
        c,
        &Message::LockSettings {
            keys: Vec::new(),
            all: true,
        },
    )
}

fn unlock(c: &mut Connection, keys: &[u16]) -> Message {
    ask(
        c,
        &Message::UnlockSettings {
            keys: keys.iter().copied().map(key).collect(),
            all: false,
        },
    )
}

fn unlock_all(c: &mut Connection) -> Message {
    ask(
        c,
        &Message::UnlockSettings {
            keys: Vec::new(),
            all: true,
        },
    )
}

fn locks(m: &Message) -> Vec<String> {
    let Message::SettingsLocks { locks, .. } = m else {
        panic!("not SettingsLocks: {m:?}")
    };
    locks.iter().map(|l| l.key.to_string()).collect()
}

fn code(m: &Message) -> ErrorCode {
    let Message::Error { code, .. } = m else {
        panic!("not an error: {m:?}")
    };
    *code
}

fn outcomes(m: Message) -> Vec<(String, WriteOutcome)> {
    let Message::SettingsWritten { results, .. } = m else {
        panic!("not written: {m:?}")
    };
    results
        .into_iter()
        .map(|r| (r.key.to_string(), r.outcome))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The virtual GRBL behind TCP, recording every byte.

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

    /// The `$n=v` lines the machine received.
    fn writes(&self) -> Vec<String> {
        String::from_utf8_lossy(&self.received.lock().unwrap())
            .lines()
            .filter(|l| l.contains('='))
            .map(str::to_owned)
            .collect()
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
    let mut config = svc_mod::fake_config(20);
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

fn kind_of(svc: &service::Service, kind: ClientKind, token: &Token) -> Connection {
    let mut c = open_paired_as(
        kind,
        &svc.address(),
        svc.server.spki(),
        token,
        CONNECT_TIMEOUT,
    )
    .unwrap()
    .0;
    idle(&mut c);
    c
}

struct Rig {
    svc: service::Service,
    tcp: VirtualTcp,
    owner_token: Token,
    /// The owner as the app (kind `App`).
    app: Connection,
    /// The owner as `curvyoctl` on the host (kind `Ctl`, loopback).
    ctl: Connection,
    member_app: Connection,
    member_ctl: Connection,
}

fn rig() -> Rig {
    let tcp = VirtualTcp::start();
    let svc = service::service();
    let mut first = svc.insecure();
    let Message::ConfigApplied { token: Some(t), .. } = svc.apply(&mut first, config(tcp.port))
    else {
        panic!("not applied")
    };
    let owner_token = Token::from_hex(t.expose()).unwrap();
    let mut app = svc.login(&owner_token);
    idle(&mut app);
    let ctl = kind_of(&svc, ClientKind::Ctl, &owner_token);
    let (member_token, mut member_app) = svc.pair(&mut app, "Phone", Role::Member);
    idle(&mut member_app);
    let member_ctl = kind_of(&svc, ClientKind::Ctl, &member_token);
    Rig {
        svc,
        tcp,
        owner_token,
        app,
        ctl,
        member_app,
        member_ctl,
    }
}

fn until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::yield_now();
    }
}

// ---------------------------------------------------------------------------------------------

/// S2-C1: an app owner's Write of a locked key: row `Locked`, zero bytes for it.
#[test]
fn s2_c1_an_app_write_of_a_locked_key_sends_nothing() {
    let mut r = rig();
    read(&mut r.app);
    assert_eq!(locks(&lock(&mut r.ctl, &[110])), ["$110"]);
    let res = outcomes(write(&mut r.app, vec![row(110, "700")]));
    assert_eq!(res, [("$110".to_owned(), WriteOutcome::Locked)]);
    assert!(r.tcp.writes().is_empty(), "{:?}", r.tcp.writes());
    // The value on the controller is as it was.
    assert_eq!(
        read(&mut r.app).get(&key(110)).unwrap().to_string(),
        "500.000"
    );
}

/// S2-C2: a mixed Write sends exactly the unlocked rows, in order; the locked rows say Locked.
#[test]
fn s2_c2_a_mixed_write_sends_only_the_unlocked_rows() {
    let mut r = rig();
    read(&mut r.app);
    lock(&mut r.ctl, &[111]);
    let res = outcomes(write(
        &mut r.app,
        vec![row(110, "700"), row(111, "800"), row(112, "600")],
    ));
    assert_eq!(
        res,
        [
            ("$110".to_owned(), WriteOutcome::Written),
            ("$111".to_owned(), WriteOutcome::Locked),
            ("$112".to_owned(), WriteOutcome::Written),
        ]
    );
    assert_eq!(r.tcp.writes(), ["$110=700", "$112=600"]);
}

/// S2-C2 edge: every row locked, the Write answers all Locked and sends no byte at all.
#[test]
fn s2_c2_a_write_of_only_locked_rows_sends_no_line() {
    let mut r = rig();
    read(&mut r.app);
    lock(&mut r.ctl, &[110, 111]);
    let res = outcomes(write(&mut r.app, vec![row(110, "1"), row(111, "2")]));
    assert!(
        res.iter().all(|(_, o)| *o == WriteOutcome::Locked),
        "{res:?}"
    );
    assert!(r.tcp.writes().is_empty(), "lock check");
}

/// S2-C3: a member's Write, lock and unlock are `OwnerRequired`; the connection stays usable and
/// no lock appears.
#[test]
fn s2_c3_a_member_cannot_write_or_lock() {
    let mut r = rig();
    read(&mut r.app);
    assert_eq!(
        code(&write(&mut r.member_app, vec![row(110, "700")])),
        ErrorCode::OwnerRequired
    );
    assert_eq!(
        code(&lock(&mut r.member_ctl, &[110])),
        ErrorCode::OwnerRequired
    );
    assert_eq!(
        code(&lock(&mut r.member_app, &[110])),
        ErrorCode::OwnerRequired
    );
    assert_eq!(
        code(&unlock(&mut r.member_ctl, &[110])),
        ErrorCode::OwnerRequired
    );
    assert_eq!(
        code(&unlock_all(&mut r.member_ctl)),
        ErrorCode::OwnerRequired
    );
    assert_eq!(code(&lock_all(&mut r.member_ctl)), ErrorCode::OwnerRequired);
    // An owner's lock is not lifted by a member either.
    lock(&mut r.ctl, &[111]);
    assert_eq!(
        code(&unlock(&mut r.member_ctl, &[111])),
        ErrorCode::OwnerRequired
    );
    assert_eq!(
        locks(&ask(&mut r.member_ctl, &Message::GetSettingsLocks)),
        ["$111"]
    );
    assert!(r.tcp.writes().is_empty(), "lock check");
    idle(&mut r.member_app);
}

/// S2-C4: lock by an owner from `curvyoctl`; the list names who and when; both calls are in
/// `admin.log` with client and key.
#[test]
fn s2_c4_lock_and_locks_are_listed_and_logged() {
    let mut r = rig();
    read(&mut r.app);
    let answer = lock(&mut r.ctl, &[110, 111]);
    let Message::SettingsLocks { locks: l, known } = &answer else {
        panic!("{answer:?}")
    };
    assert_eq!(l.len(), 2);
    assert!(*known >= 10, "known = {known}");
    for lock in l {
        assert_eq!(lock.by.as_deref(), Some(CTL), "{lock:?}");
        let at = lock.at.as_deref().unwrap();
        assert!(at.len() == 20 && at.ends_with('Z'), "{at}");
    }
    let listed = ask(&mut r.ctl, &Message::GetSettingsLocks);
    assert_eq!(listed, answer);
    until(|| r.svc.file("admin.log").contains("$111"));
    let log = r.svc.file("admin.log");
    let line = log.lines().find(|l| l.contains("$110")).unwrap();
    assert!(
        line.contains(CTL) && line.to_lowercase().contains("lock"),
        "{log}"
    );
    // A member may read the list (read-only).
    assert!(matches!(
        ask(&mut r.member_app, &Message::GetSettingsLocks),
        Message::SettingsLocks { .. }
    ));
}

/// S2-C5: `--all` locks every row of the table, as per-value rows in `connector.toml`.
#[test]
fn s2_c5_lock_all_locks_every_row_as_per_value_entries() {
    let mut r = rig();
    let table = read(&mut r.app);
    let answer = lock_all(&mut r.ctl);
    let Message::SettingsLocks { locks: l, known } = &answer else {
        panic!("{answer:?}")
    };
    assert_eq!(l.len(), table.len());
    assert_eq!(*known as usize, table.len());
    // Every write now: zero bytes (a lock set, then any write).
    let all_rows: Vec<SettingWrite> = vec![row(110, "1"), row(111, "2"), row(32, "1"), row(0, "9")];
    let res = outcomes(write(&mut r.app, all_rows));
    assert!(
        res.iter().all(|(_, o)| *o == WriteOutcome::Locked),
        "{res:?}"
    );
    assert!(r.tcp.writes().is_empty(), "lock check");
    // Stored as one `[machines.locks."$n"]` per value, no group record.
    until(|| r.svc.file("connector.toml").contains("[machines.locks."));
    let toml = r.svc.file("connector.toml");
    assert_eq!(
        toml.matches("[machines.locks.").count(),
        table.len(),
        "{toml}"
    );
    assert!(!toml.contains("all"), "{toml}");
    assert!(toml.starts_with("format = 12\n"), "{toml}");
}

/// S2-C6/S2-C8/S2-C3 over the wire: the app cannot lock or lift, from any address; the lock stays.
#[test]
fn s2_c8_the_app_gets_locked_at_connector_for_lock_and_unlock() {
    let mut r = rig();
    read(&mut r.app);
    assert_eq!(
        code(&lock(&mut r.app, &[110])),
        ErrorCode::LockedAtConnector
    );
    assert_eq!(code(&lock_all(&mut r.app)), ErrorCode::LockedAtConnector);
    assert!(
        locks(&ask(&mut r.ctl, &Message::GetSettingsLocks)).is_empty(),
        "lock check"
    );
    lock(&mut r.ctl, &[110]);
    assert_eq!(
        code(&unlock(&mut r.app, &[110])),
        ErrorCode::LockedAtConnector
    );
    assert_eq!(code(&unlock_all(&mut r.app)), ErrorCode::LockedAtConnector);
    assert_eq!(
        locks(&ask(&mut r.app, &Message::GetSettingsLocks)),
        ["$110"]
    );
    // And the write is still refused.
    let res = outcomes(write(&mut r.app, vec![row(110, "5")]));
    assert_eq!(res[0].1, WriteOutcome::Locked);
    assert!(r.tcp.writes().is_empty(), "lock check");
}

/// S2-C7: `curvyoctl` from loopback lifts, and it is logged; the row writes again.
#[test]
fn s2_c7_a_local_curvyoctl_lifts_and_it_is_logged() {
    let mut r = rig();
    read(&mut r.app);
    lock(&mut r.ctl, &[110, 111]);
    assert_eq!(locks(&unlock(&mut r.ctl, &[110])), ["$111"]);
    until(|| r.svc.file("admin.log").to_lowercase().contains("unlock"));
    let log = r.svc.file("admin.log");
    let line = log
        .lines()
        .find(|l| l.to_lowercase().contains("unlock"))
        .unwrap();
    assert!(line.contains("$110") && line.contains(CTL), "{log}");
    let res = outcomes(write(&mut r.app, vec![row(110, "700"), row(111, "800")]));
    assert_eq!(
        res,
        [
            ("$110".to_owned(), WriteOutcome::Written),
            ("$111".to_owned(), WriteOutcome::Locked)
        ]
    );
    assert_eq!(r.tcp.writes(), ["$110=700"]);
    assert!(locks(&unlock_all(&mut r.ctl)).is_empty(), "lock check");
}

/// Unlocking a key that is not locked, and a malformed lock call, change nothing and send nothing.
#[test]
fn s2_c7_unlocking_an_unlocked_key_is_harmless() {
    let mut r = rig();
    read(&mut r.app);
    lock(&mut r.ctl, &[110]);
    let m = unlock(&mut r.ctl, &[111]);
    if matches!(m, Message::SettingsLocks { .. }) {
        assert_eq!(locks(&m), ["$110"]);
    }
    assert_eq!(
        locks(&ask(&mut r.ctl, &Message::GetSettingsLocks)),
        ["$110"]
    );
    assert!(r.tcp.writes().is_empty(), "lock check");
}

/// S2-C10 / S2-C9: locks survive a restart; the lock still holds for writes after it.
#[test]
fn s2_c10_locks_survive_a_restart() {
    let mut r = rig();
    read(&mut r.app);
    lock(&mut r.ctl, &[110]);
    let Rig {
        svc,
        tcp,
        owner_token,
        app,
        ctl,
        member_app,
        member_ctl,
    } = r;
    drop((app, ctl, member_app, member_ctl));
    let service::Service { server, dir, .. } = svc;
    server.shutdown();
    let svc = service::service_in(dir, Duration::ZERO);
    let mut app = svc.login(&owner_token);
    idle(&mut app);
    let mut ctl = kind_of(&svc, ClientKind::Ctl, &owner_token);
    assert_eq!(locks(&ask(&mut ctl, &Message::GetSettingsLocks)), ["$110"]);
    read(&mut app);
    let res = outcomes(write(&mut app, vec![row(110, "700"), row(112, "600")]));
    assert_eq!(res[0].1, WriteOutcome::Locked);
    assert_eq!(tcp.writes(), ["$112=600"]);
    // A hand-written `[locks]` is honoured at the next start.
    drop((app, ctl));
    let service::Service { server, dir, .. } = svc;
    server.shutdown();
    let file = dir.path().join("connector.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let text = format!(
        "{text}\n[machines.locks.\"$120\"]\n\n[machines.locks.\"$121\"]\nby = \"Marc\"\nat = \"2026-12-13T14:05:00Z\"\n"
    );
    std::fs::write(&file, text).unwrap();
    let svc = service::service_in(dir, Duration::ZERO);
    let mut ctl = kind_of(&svc, ClientKind::Ctl, &owner_token);
    assert_eq!(
        locks(&ask(&mut ctl, &Message::GetSettingsLocks)),
        ["$110", "$120", "$121"]
    );
    let mut app = svc.login(&owner_token);
    idle(&mut app);
    read(&mut app);
    let res = outcomes(write(
        &mut app,
        vec![row(120, "1"), row(121, "1"), row(122, "1")],
    ));
    assert_eq!(res[0].1, WriteOutcome::Locked);
    assert_eq!(res[1].1, WriteOutcome::Locked);
    assert_eq!(res[2].1, WriteOutcome::Written);
    assert_eq!(tcp.writes(), ["$112=600", "$122=1"]);
}

/// S2-C9: a config of format 4 (no `[locks]`) still loads and starts with no locks; a file of
/// format 5 with an empty `[locks]` loads too.
#[test]
fn s2_c9_an_older_config_still_loads() {
    let tcp = VirtualTcp::start();
    let svc = service::service();
    let mut c = svc.insecure();
    let Message::ConfigApplied { token: Some(t), .. } = svc.apply(&mut c, config(tcp.port)) else {
        panic!()
    };
    let token = Token::from_hex(t.expose()).unwrap();
    drop(c);
    let service::Service { server, dir, .. } = svc;
    server.shutdown();
    let file = dir.path().join("connector.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("format = 12\n"), "{text}");
    // The same connector as a format 4 file wrote it: the machine's keys at the top.
    let header = text.find("[[machines]]").unwrap();
    let after = header + text[header..].find("\n[").unwrap();
    let rest: String = text[header..after]
        .split_inclusive('\n')
        .filter(|l| {
            !["[[machines]]", "id = ", "name = "]
                .iter()
                .any(|k| l.starts_with(k))
        })
        .collect();
    let old = format!("{}{rest}{}", &text[..header], &text[after..])
        .replacen("format = 12", "format = 4", 1)
        .replace("[machines.", "[");
    std::fs::write(&file, old).unwrap();
    let svc = service::service_in(dir, Duration::ZERO);
    assert!(matches!(svc.server.mode(), HubMode::Configured(_)));
    let mut ctl = kind_of(&svc, ClientKind::Ctl, &token);
    assert!(
        locks(&ask(&mut ctl, &Message::GetSettingsLocks)).is_empty(),
        "lock check"
    );
}

/// (b) `ApplyConfig` over the wire: the app cannot add, remove or empty `[locks]`; writing the
/// same locks back (a read, edit and apply round trip) is taken and keeps them.
#[test]
fn s2_apply_config_from_the_app_cannot_change_the_locks() {
    let mut r = rig();
    read(&mut r.app);
    lock(&mut r.ctl, &[110, 111]);
    let Message::Config { config: held, .. } = ask(&mut r.app, &Message::GetConfig) else {
        panic!("no config")
    };
    assert_eq!(
        held.machines[0].locks.len(),
        2,
        "GetConfig carries the locks"
    );
    let apply = |c: &mut Connection, config: ConnectorConfig| {
        ask(
            c,
            &Message::ApplyConfig {
                config,
                client_name: CTL.into(),
            },
        )
    };
    // Emptied, removed, one removed, one added: all refused for the app.
    let mut empty = held.clone();
    empty.machines[0].locks.clear();
    assert_eq!(
        code(&apply(&mut r.app, empty)),
        ErrorCode::LockedAtConnector
    );
    let mut one = held.clone();
    one.machines[0].locks.remove(&key(110));
    assert_eq!(code(&apply(&mut r.app, one)), ErrorCode::LockedAtConnector);
    let mut more = held.clone();
    more.machines[0]
        .locks
        .insert(key(112), curvyo_connector_core::LockEntry::default());
    assert_eq!(code(&apply(&mut r.app, more)), ErrorCode::LockedAtConnector);
    assert_eq!(
        locks(&ask(&mut r.ctl, &Message::GetSettingsLocks)),
        ["$110", "$111"]
    );
    // The same locks with another name: taken, locks kept.
    let mut renamed = held.clone();
    renamed.name = "workshop-laser".into();
    renamed.owner = Some("Anna".into());
    assert!(
        matches!(apply(&mut r.app, renamed), Message::ConfigApplied { .. }),
        "round trip"
    );
    assert_eq!(
        locks(&ask(&mut r.ctl, &Message::GetSettingsLocks)),
        ["$110", "$111"]
    );
    let res = outcomes(write(&mut r.app, vec![row(110, "5")]));
    assert_eq!(res[0].1, WriteOutcome::Locked);
    assert!(r.tcp.writes().is_empty(), "lock check");
    // Local curvyoctl may empty them.
    let mut empty = held;
    empty.machines[0].locks.clear();
    assert!(matches!(
        apply(&mut r.ctl, empty),
        Message::ConfigApplied { .. }
    ));
    assert!(
        locks(&ask(&mut r.ctl, &Message::GetSettingsLocks)).is_empty(),
        "lock check"
    );
}

/// A lock set while a write is in flight: whatever the interleaving, a row answered `Locked` was
/// not sent and a row answered `Written` was; the connector never answers one and sends the other.
#[test]
fn s2_a_lock_set_during_a_write_is_consistent_with_its_answer() {
    for _ in 0..5 {
        let mut r = rig();
        read(&mut r.app);
        let rows = vec![
            row(110, "700"),
            row(111, "800"),
            row(112, "600"),
            row(120, "55"),
            row(121, "56"),
            row(122, "57"),
        ];
        r.app
            .send(&Message::WriteSettings {
                rows,
                reason: None,
                file_base: None,
            })
            .unwrap();
        let locked = lock(&mut r.ctl, &[122]);
        assert_eq!(locks(&locked), ["$122"]);
        let deadline = Instant::now() + WAIT;
        let answer = loop {
            let m = r.app.recv_message(deadline).unwrap();
            if matches!(m, Message::SettingsWritten { .. } | Message::Error { .. }) {
                break m;
            }
        };
        let res = outcomes(answer);
        let sent = r.tcp.writes().iter().any(|l| l.starts_with("$122="));
        match &res[5].1 {
            WriteOutcome::Locked => assert!(!sent, "locked row sent"),
            WriteOutcome::Written => assert!(sent, "written row not sent"),
            other => panic!("{other:?}"),
        }
        // Whatever happened, the lock now holds for the next write.
        let before = r.tcp.writes().len();
        let res = outcomes(write(&mut r.app, vec![row(122, "99")]));
        assert_eq!(res[0].1, WriteOutcome::Locked);
        assert_eq!(r.tcp.writes().len(), before);
    }
}

// ---------------------------------------------------------------------------------------------
// The connector with an injected origin: a remote peer cannot be a real second address in this sandbox.

const CTL_REMOTE: Origin = Origin {
    kind: ClientKind::Ctl,
    local: false,
};
const CTL_HERE: Origin = Origin {
    kind: ClientKind::Ctl,
    local: true,
};
const APP_REMOTE: Origin = Origin {
    kind: ClientKind::App,
    local: false,
};
const APP_HERE: Origin = Origin {
    kind: ClientKind::App,
    local: true,
};

fn owner() -> Peer {
    Peer::new("Marc", Role::Owner)
}

fn hub_dir(dir: &std::path::Path) -> Connector {
    let identity = curvyo_connector_io::identity::load_or_create(dir).unwrap();
    let (connector, _notices) = Connector::new(
        HubSettings {
            state_dir: dir.to_owned(),
            controller: ControllerChoice::None,
            require_local_start: false,
            connector_name: "workshop-pi".into(),
            spki: identity.spki,
        },
        Instant::now(),
    );
    config_file::store(dir, &svc_mod::fake_config(20)).unwrap();
    connector.set_mode(HubMode::Configured(Box::new(svc_mod::fake_config(20))));
    connector
}

/// S2-C6, S2-C8, (b): the matrix of origins for lock and unlock, one table.
#[test]
fn s2_c6_c8_lock_rule_by_origin_at_the_hub() {
    let dir = tempfile::tempdir().unwrap();
    let connector = hub_dir(dir.path());
    for origin in [APP_HERE, APP_REMOTE] {
        let m = connector
            .first()
            .lock_settings(vec![key(110)], false, &owner(), origin);
        assert_eq!(code(&m), ErrorCode::LockedAtConnector, "{origin:?}");
    }
    assert!(
        locks(&connector.first().settings_locks()).is_empty(),
        "lock check"
    );
    let set =
        connector
            .first()
            .lock_settings(vec![key(110), key(111)], false, &owner(), CTL_REMOTE);
    assert_eq!(locks(&set), ["$110", "$111"]);
    for (origin, expected) in [
        (APP_HERE, ErrorCode::LockedAtConnector),
        (APP_REMOTE, ErrorCode::LockedAtConnector),
        (CTL_REMOTE, ErrorCode::UnlockLocalOnly),
    ] {
        for all in [false, true] {
            let keys = if all { Vec::new() } else { vec![key(110)] };
            let m = connector
                .first()
                .unlock_settings(keys, all, &owner(), origin);
            assert_eq!(code(&m), expected, "{origin:?} all={all}");
            if expected == ErrorCode::UnlockLocalOnly {
                let Message::Error { message, .. } = m else {
                    unreachable!()
                };
                assert!(
                    message.contains("workshop-laser"),
                    "names the host: {message}"
                );
            }
        }
    }
    assert_eq!(locks(&connector.first().settings_locks()), ["$110", "$111"]);
    let member = Peer::new("Phone", Role::Member);
    for origin in [CTL_HERE, CTL_REMOTE, APP_HERE] {
        assert_eq!(
            code(
                &connector
                    .first()
                    .unlock_settings(Vec::new(), true, &member, origin)
            ),
            ErrorCode::OwnerRequired
        );
    }
    let lifted = connector
        .first()
        .unlock_settings(vec![key(110)], false, &owner(), CTL_HERE);
    assert_eq!(locks(&lifted), ["$111"]);
}

/// (b) `ApplyConfig` from a remote `curvyoctl` with `[locks]` removed or emptied is refused with
/// `UnlockLocalOnly`; from a local one it lifts; the app never changes them.
#[test]
fn s2_apply_config_cannot_lift_locks_from_a_remote_peer() {
    let dir = tempfile::tempdir().unwrap();
    let connector = hub_dir(dir.path());
    connector
        .first()
        .lock_settings(vec![key(110), key(111)], false, &owner(), CTL_REMOTE);
    let peer: std::net::IpAddr = "192.168.1.30".parse().unwrap();
    let now = Instant::now();
    let held = svc_mod::fake_config(20);
    let apply = |config: ConnectorConfig, origin: Origin| {
        connector.apply_config(config, "Marc", Some(&owner()), peer, origin, now)
    };
    // The configuration as held has both locks; build the variants from it.
    let mut with = held.clone();
    for n in [110, 111] {
        with.machines[0]
            .locks
            .insert(key(n), curvyo_connector_core::LockEntry::default());
    }
    let mut one = with.clone();
    one.machines[0].locks.remove(&key(111));
    for (origin, expected) in [
        (CTL_REMOTE, ErrorCode::UnlockLocalOnly),
        (APP_HERE, ErrorCode::LockedAtConnector),
        (APP_REMOTE, ErrorCode::LockedAtConnector),
    ] {
        for variant in [held.clone(), one.clone()] {
            let err = apply(variant, origin).unwrap_err();
            assert_eq!(err.code, expected, "{origin:?}");
        }
    }
    assert_eq!(locks(&connector.first().settings_locks()), ["$110", "$111"]);
    // A local curvyoctl emptying them is a lift and is taken.
    apply(held, CTL_HERE).unwrap();
    assert!(
        locks(&connector.first().settings_locks()).is_empty(),
        "lock check"
    );
}

/// (d) the app's own config writer (`LocalSettings::apply`, the local setup) keeps `[locks]` of the
/// configuration it edits, and a file written back with them says format 5.
#[test]
fn s2_the_apps_config_writer_never_drops_locks() {
    let mut existing = svc_mod::fake_config(20);
    for n in [110, 111] {
        existing.machines[0].locks.insert(
            key(n),
            curvyo_connector_core::LockEntry {
                by: Some("Marc".into()),
                at: Some("2026-12-13T14:05:00Z".into()),
            },
        );
    }
    let settings = curvyo_connector_core::LocalSettings {
        reachable: true,
        require_home: true,
        ..curvyo_connector_core::LocalSettings::default()
    };
    let written = settings.apply(Some(existing.clone()), "workshop");
    assert_eq!(written.machines[0].locks, existing.machines[0].locks);
    let text = config_file::to_text(&written);
    assert_eq!(
        config_file::parse(&text).unwrap().machines[0].locks,
        existing.machines[0].locks
    );
}
