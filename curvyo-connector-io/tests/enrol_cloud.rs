//! `specs/yccg-cloud` stage d2c, the connector's enrolment (plan D2c.1 and D2c.4; criteria 67,
//! 77, 89, 118): an owner's `Enrol` on the LAN opens a pairing slot on the cloud, the code and
//! the check words come back, entering the code alone enrols nothing, and the app's machine
//! welcome after Pair makes the connector a member of the room the app founded. A second
//! enrolment is refused, a job in hand refuses it, a cancel or a room that is not the welcome's
//! leaves nothing; `--replace` rotates the LAN credentials, removes the connector from its old
//! room and enrols it in the new one. The cloud is the in-process relay with its pairing slots.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::{Duration, Instant};

use common::cloud_relay::{App, Cloud, Joiner, ROOM, identity};
use common::service::{CTL, deadline, fake_config, service_config};
use curvyo_connector_core::cloud::EnrolFailure;
use curvyo_connector_core::{ErrorCode, Message, Role};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, connect, open_paired};
use curvyo_connector_io::cloud::files;
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::RunningServer;
use curvyo_connector_io::token::Token;
use curvyo_crypto_core::Identity;
use curvyo_crypto_core::keyring::Payload;
use curvyo_sync_core::PairEvent;

/// The owner's app.
const OWNER: u8 = 1;

struct Bench {
    server: RunningServer,
    dir: tempfile::TempDir,
    owner: Connection,
    token: Token,
}

fn state(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("state")
}

impl Bench {
    /// A connector configured on the LAN with the fake controller, started again in configured
    /// mode, and its owner's LAN connection.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let cfg = service_config(&state(&dir), Duration::from_mins(30));
        let first = RunningServer::start_service(&cfg).unwrap();
        let mut setup =
            connect(&first.addr().to_string(), PinMode::Capture, CONNECT_TIMEOUT).unwrap();
        let answer = setup
            .request(
                &Message::ApplyConfig {
                    config: fake_config(1000),
                    client_name: CTL.into(),
                },
                deadline(),
            )
            .unwrap();
        let Message::ConfigApplied {
            token: Some(token), ..
        } = answer
        else {
            panic!("{answer:?}");
        };
        let token = Token::from_hex(token.expose()).unwrap();
        drop(setup);
        first.shutdown();
        let server = RunningServer::start_service(&cfg).unwrap();
        let owner = Self::open(&server, &token);
        Self {
            server,
            dir,
            owner,
            token,
        }
    }

    fn open(server: &RunningServer, token: &Token) -> Connection {
        open_paired(
            &server.addr().to_string(),
            server.spki(),
            token,
            CONNECT_TIMEOUT,
        )
        .unwrap()
        .0
    }

    /// The next answer `pick` takes on the owner's connection.
    fn next(&mut self, what: &str, pick: impl Fn(&Message) -> bool) -> Message {
        let until = Instant::now() + Duration::from_secs(40);
        loop {
            let message = self
                .owner
                .recv_message(until)
                .unwrap_or_else(|e| panic!("no {what}: {e}"));
            if pick(&message) {
                return message;
            }
        }
    }

    fn enrol(&mut self, url: &str, replace: bool) {
        self.owner
            .send(&Message::Enrol {
                url: url.to_owned(),
                replace,
            })
            .unwrap();
    }

    /// `Enrol` and its code.
    fn code(&mut self, cloud: &Cloud, replace: bool) -> String {
        self.enrol(&cloud.url, replace);
        match self.next("EnrolCode", |m| {
            matches!(m, Message::EnrolCode { .. } | Message::EnrolFailed { .. })
        }) {
            Message::EnrolCode { code, expires_in_s } => {
                assert_eq!(expires_in_s, 300);
                code.expose().to_owned()
            }
            other => panic!("{other:?}"),
        }
    }

    fn ended(&mut self) -> Message {
        self.next("the enrolment's end", |m| {
            matches!(
                m,
                Message::Enrolled { .. } | Message::EnrolFailed { .. } | Message::Error { .. }
            )
        })
    }

    fn admin_log(&self) -> String {
        std::fs::read_to_string(state(&self.dir).join("admin.log")).unwrap_or_default()
    }
}

/// The app joins the code, both sides compare; then (when `pair`) the app founds the room and
/// sends the welcome naming `genesis` (or the real one). Returns the app in the room.
fn join_and_pair(
    bench: &mut Bench,
    cloud: &Cloud,
    code: &str,
    genesis: Option<[u8; 32]>,
) -> (App, Identity) {
    let mut joiner = Joiner::join(cloud, code, identity(OWNER), "Marc's laptop");
    let Some(PairEvent::Compare { peer, words, .. }) =
        joiner.wait(|e| matches!(e, PairEvent::Compare { .. }))
    else {
        panic!("no comparison: {:?}", joiner.events);
    };
    let check = bench.next("EnrolCheck", |m| matches!(m, Message::EnrolCheck { .. }));
    assert_eq!(
        check,
        Message::EnrolCheck {
            words: words.iter().map(|w| (*w).to_owned()).collect(),
            app_fingerprint: identity(OWNER).identity().fingerprint(),
            app_name: Some("Marc's laptop".into()),
        },
        "criterion 67 c: the same words and the app's fingerprint"
    );
    // Entering the code alone enrols nothing (criterion 67 c).
    std::thread::sleep(Duration::from_millis(300));
    assert!(!files::enrolled(&state(&bench.dir)));
    let (app, hash) = App::found_for_enrolment(cloud, identity(OWNER), peer);
    joiner.enrol(ROOM, genesis.unwrap_or(hash));
    (app, peer)
}

/// Criteria 67 a to e and 89: `Enrol` prints a code valid 5 minutes and the words; the
/// connector is enrolled only after the welcome, holds `cloud/` with the room's genesis, is a
/// member the owner's app reaches through a channel as an owner, and the code is in no log. A
/// member cannot enrol, and a channel cannot.
#[test]
fn enrol_67_the_code_the_words_and_the_welcome_enrol_the_connector() {
    let mut bench = Bench::new();
    let cloud = Cloud::start();
    let code = bench.code(&cloud, false);
    let (mut app, connector) = join_and_pair(&mut bench, &cloud, &code, None);
    assert_eq!(
        bench.ended(),
        Message::Enrolled {
            room_short: "c0c0c0c0".into(),
            owner: String::new(),
        }
    );
    let (link, _) = files::load(&state(&bench.dir)).unwrap().unwrap();
    assert_eq!(link.room, ROOM);
    assert_ne!(link.genesis, [0; 32], "the welcome's genesis is stored");
    let log = bench.admin_log();
    assert!(log.contains("\tenrol-code-issued\t"), "{log}");
    assert!(log.contains("\tenrolled\t"), "{log}");
    assert!(!log.contains(&code), "the code is in no log");
    // The owner's app reaches the connector through the cloud as an owner.
    common::cloud_relay::connector_online_member(&cloud, connector.member);
    app.open("Marc's laptop");
    let told = app.wait_for("Authenticated", |m| {
        matches!(m, Message::Authenticated { .. })
    });
    assert!(matches!(
        told,
        Message::Authenticated {
            role: Role::Owner,
            ..
        }
    ));
    // A channel does not enrol (management that can lock an owner out stays on the LAN).
    app.send(&Message::Enrol {
        url: cloud.url.clone(),
        replace: true,
    });
    let refused = app.wait_for("the refusal", |m| matches!(m, Message::Error { .. }));
    assert!(
        matches!(
            refused,
            Message::Error {
                code: ErrorCode::WrongState,
                ..
            }
        ),
        "{refused:?}"
    );
    // `GetCloud` names the link.
    bench.owner.send(&Message::GetCloud).unwrap();
    let cloud_state = bench.next("Cloud", |m| matches!(m, Message::Cloud { .. }));
    assert!(
        matches!(cloud_state, Message::Cloud { room_short: Some(ref r), .. } if r == "c0c0c0c0"),
        "{cloud_state:?}"
    );
}

/// Criteria 67 a, 118 and the refusals: an enrolled connector refuses a plain `enrol`, a job
/// in hand refuses `--replace`, a plain address to another computer is refused before any byte.
#[test]
fn enrol_67_118_second_enrol_job_in_hand_and_plain_address_are_refused() {
    let mut bench = Bench::new();
    bench.enrol("ws://192.168.1.20:8787", false);
    assert_eq!(
        bench.ended(),
        Message::EnrolFailed {
            reason: EnrolFailure::NotEncrypted,
            busy: Vec::new()
        }
    );
    let cloud = Cloud::start();
    let code = bench.code(&cloud, false);
    let _app = join_and_pair(&mut bench, &cloud, &code, None);
    assert!(matches!(bench.ended(), Message::Enrolled { .. }));
    bench.enrol(&cloud.url, false);
    assert_eq!(
        bench.ended(),
        Message::EnrolFailed {
            reason: EnrolFailure::AlreadyEnrolled,
            busy: Vec::new()
        }
    );
    bench
        .owner
        .send_job("lid.gcode", "G0 X1\nG1 X2 F100\n", deadline())
        .unwrap();
    bench.enrol(&cloud.url, true);
    assert_eq!(
        bench.ended(),
        Message::EnrolFailed {
            reason: EnrolFailure::JobRunning,
            busy: Vec::new()
        }
    );
    assert!(files::enrolled(&state(&bench.dir)), "the enrolment stays");
}

/// Criterion 67: a cancel ends the enrolment with nothing written; a welcome whose genesis is
/// not the room's is `mismatch` and leaves no `cloud/`.
#[test]
fn enrol_67_a_cancel_and_another_room_leave_nothing() {
    let mut bench = Bench::new();
    let cloud = Cloud::start();
    let _code = bench.code(&cloud, false);
    bench.owner.send(&Message::CancelEnrol).unwrap();
    assert_eq!(
        bench.ended(),
        Message::EnrolFailed {
            reason: EnrolFailure::Cancelled,
            busy: Vec::new()
        }
    );
    assert!(!files::enrolled(&state(&bench.dir)));
    let code = bench.code(&cloud, false);
    let _app = join_and_pair(&mut bench, &cloud, &code, Some([0xee; 32]));
    assert_eq!(
        bench.ended(),
        Message::EnrolFailed {
            reason: EnrolFailure::Mismatch,
            busy: Vec::new()
        }
    );
    assert!(!files::enrolled(&state(&bench.dir)));
    assert!(bench.admin_log().contains("reason=mismatch"));
}

/// Criterion 77: `enrol --replace` rotates the LAN credentials (the caller gets a fresh token),
/// writes the connector's own removal into the old room, which the old owner's app sees, and
/// enrols it in the new cloud.
#[test]
fn enrol_77_replace_leaves_the_old_room_and_enrols_in_the_new_one() {
    let mut bench = Bench::new();
    let old = Cloud::start();
    let code = bench.code(&old, false);
    let (mut old_app, connector) = join_and_pair(&mut bench, &old, &code, None);
    assert!(matches!(bench.ended(), Message::Enrolled { .. }));
    common::cloud_relay::connector_online_member(&old, connector.member);
    old_app.pump();

    let new = Cloud::start();
    bench.enrol(&new.url, true);
    let rotated = bench.next("Rotated", |m| matches!(m, Message::Rotated { .. }));
    let Message::Rotated {
        token: Some(token), ..
    } = rotated
    else {
        panic!("{rotated:?}");
    };
    let code = match bench.next("EnrolCode", |m| {
        matches!(m, Message::EnrolCode { .. } | Message::EnrolFailed { .. })
    }) {
        Message::EnrolCode { code, .. } => code.expose().to_owned(),
        other => panic!("{other:?}"),
    };
    assert!(
        old_app.seen_keyring().iter().any(
            |e| matches!(e.payload, Payload::RemoveMember { member } if member == connector.member)
        ),
        "the old room got the connector's own removal"
    );
    assert!(!old.online(connector.member));
    let _app = join_and_pair(&mut bench, &new, &code, None);
    assert!(matches!(bench.ended(), Message::Enrolled { .. }));
    let (link, _) = files::load(&state(&bench.dir)).unwrap().unwrap();
    assert_eq!(link.url, new.url);
    let log = bench.admin_log();
    assert!(
        log.contains("\tcloud-left\tcurvyoctl@test\troom=c0c0c0c0\ttold "),
        "{log}"
    );
    // The rotation's fresh token is this owner's; the old one is gone.
    let fresh = Token::from_hex(token.expose()).unwrap();
    let _again = Bench::open(&bench.server, &fresh);
    assert!(
        open_paired(
            &bench.server.addr().to_string(),
            bench.server.spki(),
            &bench.token,
            CONNECT_TIMEOUT,
        )
        .is_err()
    );
}

/// An enrolled connector, its owner's app in the machine room and the connector's identity.
fn enrolled() -> (Bench, Cloud, App, Identity) {
    let mut bench = Bench::new();
    let cloud = Cloud::start();
    let code = bench.code(&cloud, false);
    let (app, connector) = join_and_pair(&mut bench, &cloud, &code, None);
    assert!(matches!(bench.ended(), Message::Enrolled { .. }));
    common::cloud_relay::connector_online_member(&cloud, connector.member);
    (bench, cloud, app, connector)
}

fn hex(bytes: &[u8]) -> String {
    curvyo_connector_io::hex::encode(bytes)
}

/// Criterion 75 (plan D2c.3, adrs.md §d.2.7): a start through a channel whose `Hello` names a
/// keyring head the connector lacks is refused `KeyringBehind` and runs nothing; Stop is never
/// refused for it; once the app hands the entry over (`KeyringEntries`) the start is taken.
#[test]
fn cloud_75_a_start_from_a_peer_whose_keyring_is_ahead_waits_for_the_entries() {
    let (_bench, _cloud, mut app, _connector) = enrolled();
    let withheld = app.sign_only(Payload::AddMember {
        identity: identity(5).identity(),
        role: curvyo_crypto_core::keyring::Role::Member,
        wraps: Vec::new(),
    });
    let heads = app.heads_hex();
    app.open_with_heads("Marc's laptop", heads);
    app.wait_for("Authenticated", |m| {
        matches!(m, Message::Authenticated { .. })
    });
    let job_id = curvyo_connector_core::Uuid::from_u128(0x75);
    app.send(&Message::Start { job_id });
    let refused = app.wait_for("the refusal", |m| matches!(m, Message::Error { .. }));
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
    app.send(&Message::Stop);
    app.send(&Message::GetStatus);
    let after = app.wait_for("an answer to Stop", |m| {
        matches!(m, Message::Error { .. } | Message::Status { .. })
    });
    assert!(
        !matches!(
            after,
            Message::Error {
                code: ErrorCode::KeyringBehind,
                ..
            }
        ),
        "Stop and status are never refused for the keyring: {after:?}"
    );
    app.send(&Message::KeyringEntries {
        entries: vec![hex(&withheld.encode().unwrap())],
    });
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        app.send(&Message::Start { job_id });
        let answer = app.wait_for("the start's answer", |m| matches!(m, Message::Error { .. }));
        if !matches!(
            answer,
            Message::Error {
                code: ErrorCode::KeyringBehind,
                ..
            }
        ) {
            break;
        }
        assert!(
            Instant::now() < until,
            "the handed-over entry was never taken"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Criterion 73 (plan D2c.2, ADR 0071 decision 7): a member of the machine room starts a job
/// through the cloud; it waits for an owner, and the owner's Start through its own channel runs it.
#[test]
fn cloud_73_a_members_start_through_the_cloud_waits_for_an_owner() {
    use curvyo_connector_core::{JobKind, JobShape, State, Uuid, job_messages};
    let (_bench, cloud, mut app, connector) = enrolled();
    let tablet_keys = identity(3);
    app.add(&tablet_keys, curvyo_crypto_core::keyring::Role::Member);
    let mut tablet = App::enter_identity(&cloud, tablet_keys, connector).expect("admitted");
    tablet.open("Tablet");
    let told = tablet.wait_for("Authenticated", |m| {
        matches!(m, Message::Authenticated { .. })
    });
    assert!(
        matches!(
            told,
            Message::Authenticated {
                role: Role::Member,
                ..
            }
        ),
        "{told:?}"
    );
    let job_id = Uuid::from_u128(0x73);
    let (submit, chunks) = job_messages(
        job_id,
        JobShape::laser(JobKind::Job),
        None,
        &[],
        "lid.gcode",
        "G0 X1\nG1 X2 F100\n",
    );
    tablet.send(&submit);
    for chunk in chunks {
        tablet.send(&chunk);
    }
    tablet.wait_for("JobAccepted", |m| matches!(m, Message::JobAccepted { .. }));
    tablet.send(&Message::Start { job_id });
    tablet.wait_for("the wait for an owner", |m| {
        matches!(
            m,
            Message::Status {
                state: State::AwaitingLocalStart,
                ..
            }
        )
    });
    app.open("Marc's laptop");
    app.wait_for("Authenticated", |m| {
        matches!(m, Message::Authenticated { .. })
    });
    app.send(&Message::Start { job_id });
    app.wait_for("the job running or done", |m| {
        matches!(
            m,
            Message::Status {
                state: State::Running | State::Done { .. },
                ..
            }
        )
    });
}

/// Criterion 80 (plan D2c.4, adrs.md §d.2.9): Rotate credentials on an enrolled connector makes
/// a next cloud identity in `cloud/next-identity.key` (0600), names it in `Rotated.identity_next`
/// and in a channel's `Welcome.cloud.rotation_next`; the owner's channel is still taken.
#[test]
fn cloud_80_rotate_makes_the_next_cloud_identity_and_names_it() {
    let (mut bench, _cloud, mut app, _connector) = enrolled();
    bench.owner.send(&Message::Rotate).unwrap();
    let rotated = bench.next("Rotated", |m| {
        matches!(m, Message::Rotated { .. } | Message::Error { .. })
    });
    let Message::Rotated {
        identity_next: Some(next),
        ..
    } = rotated
    else {
        panic!("{rotated:?}");
    };
    assert_eq!(next.len(), 128, "{next}");
    let file = state(&bench.dir).join("cloud/next-identity.key");
    assert_eq!(std::fs::read(&file).unwrap().len(), 64);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    app.open("Marc's laptop");
    let welcome = app.wait_for("Welcome", |m| matches!(m, Message::Welcome { .. }));
    let Message::Welcome {
        cloud: Some(cloud), ..
    } = welcome
    else {
        panic!("{welcome:?}");
    };
    assert_eq!(cloud.rotation_next.as_deref(), Some(next.as_str()));
    assert_ne!(cloud.keyring_heads, Vec::<String>::new());
    app.wait_for("Authenticated", |m| {
        matches!(m, Message::Authenticated { .. })
    });
}
