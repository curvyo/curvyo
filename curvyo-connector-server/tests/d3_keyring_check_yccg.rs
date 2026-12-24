//! `specs/yccg-cloud` stage d3's keyring rows of the penetration checklist (adrs.md §d.4, criterion
//! 94; criterion 75): against a real `curvyo-sync-server` process `S` and a real connector process
//! `K` with the fake controller, as the d2 check: a forged keyring entry, an entry the cloud
//! withholds, and an older keyring served (rollback). Neither process crashes and no job starts.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use super::d2_check_yccg::cloud_relay::{App, Cloud, ROOM, identity};
use super::d2_check_yccg::{D2, OWNER, Process, WAIT, authenticated_within, sync_server_bin};
use curvyo_connector_core::{ErrorCode, JobResult, Message, State, Uuid};
use curvyo_crypto_core::IdentityKeys;
use curvyo_crypto_core::keyring::{Entry, EntryHash, Payload, Role};
use curvyo_sync_core::{ClientFrame, PROTOCOL_MACHINE, RelayFrame};

/// A member the owner adds or a forger names.
const NEW_MEMBER: u8 = 7;

fn hex(bytes: &[u8]) -> String {
    curvyo_connector_io::hex::encode(bytes)
}

/// The entries `K` keeps in `keyring.bin`.
fn kept(d2: &D2) -> usize {
    curvyo_connector_io::cloud::keyring_store::load(d2.state.path())
        .unwrap()
        .len()
}

/// The owner's keyring heads as entry hashes.
fn heads(app: &App) -> Vec<EntryHash> {
    app.heads_hex()
        .iter()
        .map(|h| {
            let mut bytes = [0u8; 32];
            for (i, b) in bytes.iter_mut().enumerate() {
                *b = u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap();
            }
            EntryHash(bytes)
        })
        .collect()
}

/// Dials the machine room proving `keys`, answering the challenge; whether `S` sends a `Welcome`
/// within `for_`.
fn welcomed_within(cloud: &Cloud, keys: &IdentityKeys, for_: Duration) -> bool {
    let stream = std::net::TcpStream::connect(cloud.url.trim_start_matches("ws://")).unwrap();
    let (mut socket, _) = tungstenite::client(format!("{}/", cloud.url), stream).unwrap();
    socket
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(5)))
        .unwrap();
    let send = |socket: &mut tungstenite::WebSocket<std::net::TcpStream>, frame: ClientFrame| {
        socket
            .send(tungstenite::Message::binary(frame.encode()))
            .unwrap();
    };
    send(
        &mut socket,
        ClientFrame::Hello {
            protocol: PROTOCOL_MACHINE,
            room: ROOM,
            since_seq: 0,
            identity: keys.identity().member,
        },
    );
    let until = Instant::now() + for_;
    while Instant::now() < until {
        let bytes = match socket.read() {
            Ok(tungstenite::Message::Binary(bytes)) => bytes,
            Ok(_) => continue,
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(_) => return false,
        };
        match RelayFrame::decode(&bytes).unwrap() {
            RelayFrame::Challenge { nonce } => {
                let mut message = b"curvyo-relay-v1".to_vec();
                message.extend_from_slice(&ROOM.0);
                message.extend_from_slice(&nonce);
                send(
                    &mut socket,
                    ClientFrame::Proof {
                        signature: keys.sign(&message),
                    },
                );
            }
            RelayFrame::Welcome { .. } => return true,
            RelayFrame::Refused { .. } => return false,
            _ => {}
        }
    }
    false
}

fn assert_nothing_ran(d2: &mut D2) {
    assert!(d2.k.alive(), "K crashed");
    assert!(d2.s.alive(), "S crashed");
    assert_eq!(d2.jobs_log().lines().count(), 0, "a job started");
}

/// Criterion 94 (forged keyring entry): an `AddMember` signed by a key that is no admin of the
/// room, handed to `S` on the owner's admitted connection, admits nobody: the named member gets no
/// channel to `K`, `K` keeps no such entry, and the owner still runs a job.
#[test]
fn d3_94_a_forged_keyring_entry_admits_nobody() {
    let mut d2 = D2::start();
    let before = kept(&d2);
    let forged = Entry::sign(
        heads(&d2.app),
        &identity(9),
        Payload::AddMember {
            identity: identity(NEW_MEMBER).identity(),
            role: Role::Admin,
            wraps: Vec::new(),
        },
    )
    .unwrap();
    d2.app.frame(&ClientFrame::Keyring {
        entry: forged.encode().unwrap(),
    });
    std::thread::sleep(Duration::from_millis(500));
    // `S` never welcomes the named member (it neither refuses nor answers; 3 s here, the relay
    // helper's 10 s would make this a night test).
    assert!(
        !welcomed_within(&d2.cloud, &identity(NEW_MEMBER), Duration::from_secs(3)),
        "S admitted a member of a forged entry"
    );
    assert_eq!(kept(&d2), before, "K kept the forged entry");
    assert_nothing_ran(&mut d2);
    if d2.app.ended {
        assert!(d2.app.open_when_online("Headless app"));
    }
    assert_eq!(
        d2.run_job(Uuid::from_u128(0xf0)),
        State::Done {
            result: JobResult::Completed
        }
    );
}

/// Criterion 75 (withheld entry): the owner's app signs an entry the cloud never carries and names
/// it in its `Hello`; `K` refuses the start `KeyringBehind` and runs nothing until the app hands the
/// entry over inside the channel, then the job completes.
#[test]
fn d3_75_an_entry_the_cloud_withholds_holds_the_start_until_the_app_hands_it_over() {
    let mut d2 = D2::start();
    let withheld = d2.app.sign_only(Payload::AddMember {
        identity: identity(NEW_MEMBER).identity(),
        role: Role::Member,
        wraps: Vec::new(),
    });
    let named = d2.app.heads_hex();
    d2.app.open_with_heads("Headless app", named);
    d2.app.wait_for("Authenticated", |m| {
        matches!(m, Message::Authenticated { .. })
    });
    let probe = Uuid::from_u128(0x75);
    d2.app.send(&Message::Start { job_id: probe });
    let refused = d2
        .app
        .wait_for("the refusal", |m| matches!(m, Message::Error { .. }));
    assert!(
        matches!(
            refused,
            Message::Error {
                code: ErrorCode::KeyringBehind,
                ..
            }
        ),
        "{refused:?}"
    );
    assert_nothing_ran(&mut d2);
    d2.app.send(&Message::KeyringEntries {
        entries: vec![hex(&withheld.encode().unwrap())],
    });
    let until = Instant::now() + WAIT;
    loop {
        d2.app.send(&Message::Start { job_id: probe });
        let answer = d2
            .app
            .wait_for("the start's answer", |m| matches!(m, Message::Error { .. }));
        if !matches!(
            answer,
            Message::Error {
                code: ErrorCode::KeyringBehind,
                ..
            }
        ) {
            break;
        }
        assert!(Instant::now() < until, "the handed-over entry never counts");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(
        d2.run_job(Uuid::from_u128(0x76)),
        State::Done {
            result: JobResult::Completed
        }
    );
}

/// `S` stopped with SIGTERM; it is gone before this returns.
fn stop_s(d2: &mut D2) {
    let _ = Command::new("kill")
        .arg("-TERM")
        .arg(d2.s_pid().to_string())
        .status();
    let until = Instant::now() + WAIT;
    while d2.s.alive() {
        assert!(Instant::now() < until, "S does not exit");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// `S` again on the address `K` dials, on `data`.
fn start_s(d2: &mut D2, data: &Path) {
    let listen = d2.cloud.url.trim_start_matches("ws://").to_owned();
    let mut s = Process::spawn(
        Command::new(sync_server_bin())
            .args(["--listen", &listen, "--data"])
            .arg(data),
    );
    s.line_until(|l| l.contains(" event=listening address="));
    d2.s = s;
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Criterion 75 (rollback, a cloud serving an older keyring): `S`'s data directory saved after the
/// enrolment, an owner's `AddMember` that `K` keeps, then `S` restarted on the saved directory.
/// `K` says so and takes no channel; neither process crashes and no job starts.
#[test]
fn d3_75_a_real_server_serving_an_older_keyring_is_refused() {
    let mut d2 = D2::start();
    let peer = d2.connector_identity;
    let saved = tempfile::tempdir().unwrap();
    stop_s(&mut d2);
    copy_dir(d2.data.path(), saved.path());
    let data = d2.data.path().to_owned();
    start_s(&mut d2, &data);

    let mut owner = App::enter_identity(&d2.cloud, identity(OWNER), peer).expect("admitted");
    assert!(!owner.seen_keyring().is_empty(), "the keyring is served");
    let before = kept(&d2);
    owner.add(&identity(NEW_MEMBER), Role::Member);
    let until = Instant::now() + WAIT;
    while kept(&d2) <= before {
        assert!(Instant::now() < until, "K never keeps the AddMember");
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(owner);

    stop_s(&mut d2);
    std::fs::remove_dir_all(&data).unwrap();
    copy_dir(saved.path(), &data);
    start_s(&mut d2, &data);
    d2.k.line_until(|l| l.contains(curvyo_connector_io::cloud::ROLLBACK_TEXT));
    let mut owner = App::enter_identity(&d2.cloud, identity(OWNER), peer).expect("admitted");
    owner.open("Headless app");
    assert!(
        !authenticated_within(&mut owner, Duration::from_secs(3)),
        "a channel through a cloud that rolled the keyring back"
    );
    assert_nothing_ran(&mut d2);
}
