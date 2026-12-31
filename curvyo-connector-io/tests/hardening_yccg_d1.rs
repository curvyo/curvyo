//! `specs/yccg-cloud` slice d1 on the local network: the slot table (78), the secret files (79),
//! token expiry, renewal and Rotate credentials (80), the logged refusals and `GetLogSince` (81).
//! Waiting is by condition with a long deadline, never by sleep.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::Read as _;
use std::net::TcpStream;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::time::Instant;

use common::service::{Service, code_of, deadline, service};
use common::{JOB, WAIT, config, wait_state};
use curvyo_connector_core::{ErrorCode, LogName, Message, Role, State, Unpaired};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, ClientError, connect, open_paired};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::RunningServer;
use curvyo_connector_io::token::Token;

/// Criterion 78: 100 idle sockets from one address hold 2 places; the rest are closed at once,
/// and an owner from another address still pairs and logs in.
#[test]
#[cfg_attr(
    windows,
    ignore = "a listen on [::] takes IPv6 only on Windows, the test dials 127.0.0.1 too (docs/technical-debt.md)"
)]
fn d1_100_idle_sockets_from_one_address_leave_room_for_the_owner() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = config(dir.path().to_owned(), 20, None);
    cfg.listen = "[::]:0".parse().unwrap();
    let server = RunningServer::start(&cfg).unwrap();
    let port = server.addr().port();
    let idle: Vec<TcpStream> = (0..100)
        .map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap())
        .collect();
    for socket in &idle {
        socket.set_nonblocking(true).unwrap();
    }
    let until = Instant::now() + WAIT;
    let mut closed = vec![false; idle.len()];
    while closed.iter().filter(|c| **c).count() < 98 {
        assert!(Instant::now() < until, "the extra sockets were not closed");
        for (socket, closed) in idle.iter().zip(closed.iter_mut()) {
            let mut byte = [0u8; 1];
            match (&*socket).read(&mut byte) {
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Ok(_) | Err(_) => *closed = true,
            }
        }
        std::thread::yield_now();
    }
    assert_eq!(closed.iter().filter(|c| **c).count(), 98);
    let address = format!("[::1]:{port}");
    let code = server.current_code().unwrap();
    let record = connect(&address, PinMode::Capture, CONNECT_TIMEOUT)
        .unwrap()
        .pair(&code, "Owner laptop", Instant::now() + WAIT)
        .unwrap();
    let (mut owner, _) =
        open_paired(&address, record.spki, &record.token, CONNECT_TIMEOUT).unwrap();
    owner.send(&Message::GetStatus).unwrap();
    drop(idle);
}

/// Criterion 78 over real sockets: a TCP socket that never starts TLS and a TLS connection that
/// sends no frame after its `Hello` are both closed by the connector, not before 10 s of
/// silence (a lower bound: a slow machine only makes the cut later), while an owner logged in
/// meanwhile stays. The wait is for the close (nightly: it lasts 10 s).
#[test]
fn d1_nightly_a_silent_socket_is_cut_after_10_s_and_a_logged_in_owner_stays() {
    let (s, mut owner, _) = configured();
    let started = Instant::now();
    let raw = TcpStream::connect(s.server.addr()).unwrap();
    let mut silent = s.insecure();
    let until = Instant::now() + 3 * WAIT;
    let cut = loop {
        match silent.recv_message(until) {
            Ok(_) => {}
            Err(e) => break e,
        }
    };
    assert!(!matches!(cut, ClientError::TimedOut), "{cut:?}");
    raw.set_read_timeout(Some(3 * WAIT)).unwrap();
    let mut byte = [0u8; 1];
    assert!(matches!((&raw).read(&mut byte), Ok(0) | Err(_)));
    assert!(
        started.elapsed() >= std::time::Duration::from_secs(10),
        "cut only after 10 s of silence"
    );
    owner.send(&Message::GetStatus).unwrap();
    common::wait_for(&mut owner, |_| true);
}

/// Criterion 78, the limit raised to 32 by `specs/0177` criterion 46: the last place is kept for
/// an owner; the next one is answered `Busy` and nothing open is closed.
#[test]
fn d1_the_33rd_login_is_busy_and_the_32nd_place_is_an_owners() {
    let (s, mut owner, token) = configured();
    let (member_token, member) = s.pair(&mut owner, "Tablet", Role::Member);
    let spki = s.server.spki();
    let mut open = vec![owner, member];
    // Members up to 31 places in all.
    loop {
        match open_paired(&s.address(), spki, &member_token, CONNECT_TIMEOUT) {
            Ok((c, _)) => open.push(c),
            Err(e) => {
                assert!(format!("{e:?}").contains("Busy"), "{e:?}");
                break;
            }
        }
        assert!(open.len() <= 32, "more than 32 connections");
    }
    assert_eq!(open.len(), 31, "a member never takes the 32nd place");
    let (mut last, _) = open_paired(&s.address(), spki, &token, CONNECT_TIMEOUT).unwrap();
    last.send(&Message::GetStatus).unwrap();
    let Err(one_more) = open_paired(&s.address(), spki, &token, CONNECT_TIMEOUT) else {
        panic!("a 33rd connection");
    };
    assert!(format!("{one_more:?}").contains("Busy"), "{one_more:?}");
    for c in &mut open {
        // `request` skips a pushed `Status`; the answer to `GetStatus` is read as one.
        c.send(&Message::GetStatus).unwrap();
        common::wait_for(c, |_| true);
    }
}

/// The architect's risk of d1: a maintenance setup form holding an unauthenticated connection
/// open does not keep `curvyoctl apply-config` from the same address out.
#[test]
fn d1_a_held_form_connection_and_apply_config_from_the_same_address() {
    let s = service();
    let mut form = s.insecure();
    form.send(&Message::GetStatus).unwrap();
    let (mut owner, _) = s.setup(20);
    owner.send(&Message::GetStatus).unwrap();
    common::wait_for(&mut owner, |_| true);
    drop(form);
}

fn configured() -> (Service, curvyo_connector_io::client::Connection, Token) {
    let s = service();
    let (owner, token) = s.setup(20);
    (s, owner, token)
}

fn set_issued(s: &Service, days_ago: i64) {
    let path = s.dir.path().join("clients.json");
    let mut file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let at = (time::OffsetDateTime::now_utc() - time::Duration::days(days_ago))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    for client in file["clients"].as_array_mut().unwrap() {
        client["issued"] = serde_json::Value::String(at.clone());
    }
    std::fs::write(&path, serde_json::to_string_pretty(&file).unwrap()).unwrap();
}

/// Criterion 80 (i, ii): a token of 91 days is refused `TokenExpired` and the refusal logged
/// without the token; one of 46 days logs in and gets a successor, which then replaces it.
#[test]
fn d1_an_expired_token_is_refused_and_an_old_one_renewed() {
    let (s, owner, token) = configured();
    drop(owner);
    set_issued(&s, 91);
    let mut raw = connect(
        &s.address(),
        PinMode::Expect(s.server.spki()),
        CONNECT_TIMEOUT,
    )
    .unwrap();
    let answer = raw
        .request(
            &Message::Auth {
                token: token.to_hex().to_string(),
                member: None,
            },
            deadline(),
        )
        .unwrap();
    assert_eq!(
        code_of(&answer),
        Some(ErrorCode::TokenExpired),
        "{answer:?}"
    );
    let admin = s.file("admin.log");
    assert!(
        admin.contains("\tauth-failed\t") && admin.contains("expired"),
        "{admin}"
    );
    assert!(!admin.contains(&*token.to_hex()), "no token in the log");

    set_issued(&s, 46);
    let (renewed, _) = open_paired(&s.address(), s.server.spki(), &token, CONNECT_TIMEOUT).unwrap();
    let mut renewed = renewed;
    let next = renewed.renewed.take().expect("a successor token");
    assert!(s.file("admin.log").contains("\ttoken-renewed\t"));
    // The old token still works until the successor is used once.
    assert!(open_paired(&s.address(), s.server.spki(), &token, CONNECT_TIMEOUT).is_ok());
    let (fresh, _) = open_paired(&s.address(), s.server.spki(), &next, CONNECT_TIMEOUT).unwrap();
    assert!(
        fresh.renewed.is_none(),
        "a fresh token is not renewed again"
    );
    assert!(matches!(
        open_paired(&s.address(), s.server.spki(), &token, CONNECT_TIMEOUT),
        Err(ClientError::NoLongerPaired)
    ));
}

/// Criterion 80 (v, LAN half): Rotate credentials while a job runs: a new key, the owner's new
/// token, every other client unpaired and disconnected, the job completes.
#[test]
fn d1_rotate_while_a_job_runs_unpairs_the_others_and_the_job_completes() {
    let (s, mut owner, token) = configured();
    let old_spki = s.server.spki();
    let (tablet_token, mut tablet) = s.pair(&mut owner, "Tablet", Role::Member);
    let job = owner
        .send_job("long.gcode", &JOB.repeat(20), deadline())
        .unwrap();
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    wait_state(&mut owner, State::Running);
    let answer = owner.request(&Message::Rotate, deadline()).unwrap();
    let Message::Rotated {
        token: Some(new_token),
        spki_sha256,
        unpaired,
        ..
    } = answer
    else {
        panic!("{answer:?}");
    };
    let new_spki = s.server.spki();
    assert_ne!(new_spki, old_spki);
    assert_eq!(spki_sha256, new_spki.to_hex());
    assert_eq!(
        unpaired,
        [Unpaired {
            name: "Tablet".to_owned(),
            role: Role::Member
        }]
    );
    // The tablet's connection ends; the owner's goes on and the job completes.
    let until = Instant::now() + WAIT;
    while tablet.recv_message(until).is_ok() {}
    let done = wait_state(
        &mut owner,
        State::Done {
            result: curvyo_connector_core::JobResult::Completed,
        },
    );
    assert!(matches!(done, Message::Status { .. }));
    // The old key is gone, the old tokens too; the new token logs in under the new key.
    assert!(open_paired(&s.address(), old_spki, &token, CONNECT_TIMEOUT).is_err());
    assert!(matches!(
        open_paired(&s.address(), new_spki, &tablet_token, CONNECT_TIMEOUT),
        Err(ClientError::NoLongerPaired)
    ));
    let new_token = Token::from_hex(new_token.expose()).unwrap();
    assert!(open_paired(&s.address(), new_spki, &new_token, CONNECT_TIMEOUT).is_ok());
    assert!(
        s.file("admin.log")
            .contains("\trotated\tcurvyoctl@test\t\t1 must pair again")
    );
    assert!(s.file("jobs.log").contains("\tlong.gcode\tCompleted\t"));
}

/// Criterion 79: the key, the client list and the logs are readable by the connector's user
/// only; the token is in none of them.
#[cfg(unix)] // file modes are a Unix notion; Windows keeps the files under the user's ACL
#[test]
fn d1_secret_files_are_0600_and_hold_no_token() {
    let (s, mut owner, token) = configured();
    let job = owner.send_job("one.gcode", JOB, deadline()).unwrap();
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    wait_state(
        &mut owner,
        State::Done {
            result: curvyo_connector_core::JobResult::Completed,
        },
    );
    for file in ["identity.pem", "clients.json", "admin.log", "jobs.log"] {
        let path = curvyo_connector_io::machine_dir::path_of(s.dir.path(), file);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{file}");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(&*token.to_hex()), "{file} holds the token");
    }
}

/// Criterion 81: a failed pairing is logged with the address and the reason; `GetLogSince 0`
/// gives the chain's header and every chained line, which verifies.
#[test]
fn d1_a_failed_pairing_is_logged_and_get_log_since_verifies() {
    let (s, mut owner, _) = configured();
    let refused = s
        .insecure()
        .pair("ABCD-EFGH", "Stranger", Instant::now() + WAIT);
    assert!(refused.is_err());
    let admin = s.file("admin.log");
    assert!(
        admin.contains("\tpair-failed\t\t127.0.0.1\tno-code"),
        "{admin}"
    );
    let answer = owner
        .request(
            &Message::GetLogSince {
                log: LogName::Admin,
                n: 0,
            },
            deadline(),
        )
        .unwrap();
    let Message::LogLines { lines, .. } = answer else {
        panic!("{answer:?}");
    };
    assert!(lines[0].starts_with(curvyo_connector_core::log_chain::CHAIN_HEADER));
    let report = curvyo_connector_core::log_chain::verify(&lines.join("\n"));
    assert!(report.intact(), "{report:?}");
    assert!(lines.len() >= 3, "{lines:?}");
}

/// Criterion 80: the app's standing connection keeps a successor it gets, and every try takes
/// the token stored now, so a token renewed on another connection is the one it uses next.
#[test]
fn d1_the_watcher_keeps_a_renewed_token_and_reads_the_stored_one_at_every_try() {
    use curvyo_connector_io::watch::{WatchEvent, watch_with};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    let (s, owner, token) = configured();
    drop(owner);
    set_issued(&s, 46);
    let stored = Mutex::new(Token::from_hex(&token.to_hex()));
    let stop = AtomicBool::new(false);
    let statuses = Mutex::new(0);
    let read = || {
        stored
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|t| Token::from_hex(&t.to_hex()))
    };
    let keep = |next: &Token| *stored.lock().unwrap() = Token::from_hex(&next.to_hex());
    let dial = || {
        let token = read().ok_or(ClientError::NoLongerPaired)?;
        let (mut connection, status) =
            open_paired(&s.address(), s.server.spki(), &token, CONNECT_TIMEOUT)?;
        if let Some(next) = connection.renewed.take() {
            keep(&next);
        }
        Ok((connection, status))
    };
    watch_with(
        &dial,
        std::time::Duration::from_millis(20),
        &stop,
        &|| true,
        |event| {
            if matches!(event, WatchEvent::Status(_)) {
                let mut seen = statuses.lock().unwrap();
                *seen += 1;
                // Drop the connection once: the next try must log in with the successor.
                stop.store(*seen >= 1, Ordering::Relaxed);
            }
        },
    );
    let next = read().unwrap();
    assert_ne!(
        next.sha256_hex(),
        token.sha256_hex(),
        "the successor is kept"
    );
    // The successor works; using it ends the old token.
    assert!(open_paired(&s.address(), s.server.spki(), &next, CONNECT_TIMEOUT).is_ok());
    assert!(matches!(
        open_paired(&s.address(), s.server.spki(), &token, CONNECT_TIMEOUT),
        Err(ClientError::NoLongerPaired)
    ));
    // A pairing that is gone ends the watcher at once.
    *stored.lock().unwrap() = None;
    stop.store(false, Ordering::Relaxed);
    let ended = Mutex::new(Vec::new());
    watch_with(
        &dial,
        std::time::Duration::from_millis(20),
        &stop,
        &|| true,
        |event| ended.lock().unwrap().push(format!("{event:?}")),
    );
    assert_eq!(
        ended.into_inner().unwrap(),
        [format!(
            "{:?}",
            WatchEvent::Failed(ClientError::NoLongerPaired)
        )]
    );
}

/// `specs/0177` MM12: a second login with the old token gets no second successor, which would
/// kill the one the first login is about to store.
#[test]
fn an_unused_successor_is_not_replaced_within_a_minute() {
    let (s, _owner, token) = configured();
    set_issued(&s, 46);
    let spki = s.server.spki();
    let (mut first, _) = open_paired(&s.address(), spki, &token, CONNECT_TIMEOUT).unwrap();
    let next = first.renewed.take().expect("a successor token");
    let (second, _) = open_paired(&s.address(), spki, &token, CONNECT_TIMEOUT).unwrap();
    assert!(second.renewed.is_none(), "a second successor");
    open_paired(&s.address(), spki, &next, CONNECT_TIMEOUT).unwrap();
}
