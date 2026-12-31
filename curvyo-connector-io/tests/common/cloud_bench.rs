//! A connector run as a service with its grbl-serial controller on the virtual GRBL, enrolled in
//! the machine room of an in-process cloud ([`super::cloud_relay`]), its owner's LAN connection
//! and the owner's app in the room (`specs/yccg-cloud` plan D2b.5 and D2c).
//!
//! The enrolled state is a fixture: `cloud/link.json` and `cloud/identity.key` are written before
//! the start, the machine room is founded by the owner's app with the connector an admin.
#![cfg(target_os = "linux")]
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::cloud_relay::{App, Cloud, ROOM, connector_online, identity, identity_entropy};
use super::service::{CTL, deadline, fake_config, service_config};
use super::virtual_pty::VirtualPty;
use super::{WAIT, state_of, wait_state};
use curvyo_connector_core::{
    ControllerConfig, JobKind, JobResult, JobShape, Message, Role, State, Uuid, job_messages,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, connect, open_paired};
use curvyo_connector_io::cloud::{CloudLink, LinkState, files};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::RunningServer;
use curvyo_connector_io::token::Token;
use curvyo_crypto_core::keyring::Role as RoomRole;

pub const JOB: &str =
    include_str!("../../../curvyo-laser-core/tests/fixtures/output/grbl/raster_grey_m4.gcode");
pub const MID_JOB: u32 = 40;
/// The owner's app.
pub const OWNER: u8 = 1;
/// The connector.
pub const K: u8 = 2;
/// A member's tablet.
pub const TABLET: u8 = 3;
pub const COMPLETED: State = State::Done {
    result: JobResult::Completed,
};

pub struct Bench {
    pub server: RunningServer,
    pub pty: VirtualPty,
    pub dir: tempfile::TempDir,
    pub owner: Connection,
    /// The owner's LAN token.
    pub token: Token,
    pub cloud: Cloud,
    pub app: App,
    pub notices: std::sync::mpsc::Receiver<String>,
}

pub fn cfg_for(state: &std::path::Path) -> curvyo_connector_io::server::ServiceConfig {
    let mut cfg = service_config(state, Duration::from_mins(30));
    cfg.timing.serial = Timing {
        retry: Duration::from_millis(100),
        identify: Duration::from_secs(2),
        poll_fast: Duration::from_millis(50),
        poll_slow: Duration::from_millis(200),
        ..Timing::default()
    };
    cfg
}

impl Bench {
    /// The connector configured on the LAN, then started again enrolled in the in-process
    /// cloud's machine room (`unreachable`: a free port nobody listens on).
    pub fn new(unreachable: bool) -> Self {
        Self::with_cloud(Cloud::start(), unreachable)
    }

    /// [`Self::new`] with `cloud` as the cloud.
    pub fn with_cloud(cloud: Cloud, unreachable: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("ttyVGRBL");
        let pty = VirtualPty::plug_with(&link, &[(32, "1")]);
        let state = dir.path().join("state");
        let first = RunningServer::start_service(&cfg_for(&state)).unwrap();
        let mut setup =
            connect(&first.addr().to_string(), PinMode::Capture, CONNECT_TIMEOUT).unwrap();
        let mut config = fake_config(0);
        config.machines[0].controller = ControllerConfig::GrblSerial {
            port: link.to_str().unwrap().to_owned(),
            baud: 115_200,
            spindle: false,
            homing_timeout_s: curvyo_connector_core::DEFAULT_HOMING_TIMEOUT_S,
        };
        let answer = setup
            .request(
                &Message::ApplyConfig {
                    config,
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

        let app = App::found(&cloud, identity(OWNER), &identity(K));
        let url = if unreachable {
            let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("ws://{}", free.local_addr().unwrap());
            drop(free);
            url
        } else {
            cloud.url.clone()
        };
        files::store(
            &state,
            &CloudLink {
                url,
                room: ROOM,
                genesis: super::cloud_relay::genesis(&identity(OWNER), &identity(K))
                    .try_hash()
                    .unwrap()
                    .0,
                state: LinkState::Linked,
            },
        )
        .unwrap();
        files::store_identity(&state, &identity_entropy(K)).unwrap();
        let server = RunningServer::start_service(&cfg_for(&state)).unwrap();
        let notices = server.take_notices().unwrap();
        let (mut owner, status) = open_paired(
            &server.addr().to_string(),
            server.spki(),
            &token,
            CONNECT_TIMEOUT,
        )
        .unwrap();
        if state_of(&status) != State::Idle {
            wait_state(&mut owner, State::Idle);
        }
        Self {
            server,
            pty,
            dir,
            owner,
            token,
            cloud,
            app,
            notices,
        }
    }

    /// The connector shut down and started again on the same state directory; the owner's LAN
    /// connection opened again with [`Self::token`].
    #[must_use]
    pub fn restart(self) -> Self {
        self.restart_marked().0
    }

    /// [`Self::restart`], with the [`Self::mark`] taken after the old connector ended and before
    /// the new one started: everything the new process sent to the controller follows it.
    #[must_use]
    pub fn restart_marked(self) -> (Self, usize) {
        let Self {
            server,
            pty,
            dir,
            token,
            cloud,
            app,
            ..
        } = self;
        server.shutdown();
        let mark = pty.received.lock().unwrap().len();
        let server = RunningServer::start_service(&cfg_for(&dir.path().join("state"))).unwrap();
        let notices = server.take_notices().unwrap();
        let (owner, _) = open_paired(
            &server.addr().to_string(),
            server.spki(),
            &token,
            CONNECT_TIMEOUT,
        )
        .unwrap();
        let bench = Self {
            server,
            pty,
            dir,
            owner,
            token,
            cloud,
            app,
            notices,
        };
        (bench, mark)
    }

    /// The bytes the controller received since `mark`, real-time bytes included.
    pub fn raw_since(&self, mark: usize) -> Vec<u8> {
        self.pty.received.lock().unwrap()[mark..].to_vec()
    }

    pub fn state_dir(&self) -> std::path::PathBuf {
        self.dir.path().join("state")
    }

    pub fn mark(&self) -> usize {
        self.pty.received.lock().unwrap().len()
    }

    pub fn lines_since(&self, mark: usize) -> Vec<String> {
        let received = self.pty.received.lock().unwrap();
        let text: Vec<u8> = received[mark..]
            .iter()
            .copied()
            .filter(|b| !matches!(b, b'?' | b'!' | b'~' | 0x18) && *b < 0x80)
            .collect();
        String::from_utf8_lossy(&text)
            .lines()
            .map(str::to_owned)
            .collect()
    }

    pub fn freeze(&self, on: bool) {
        self.pty.frozen.store(on, Ordering::Relaxed);
    }

    pub fn until_done(&self) -> State {
        let until = Instant::now() + 6 * WAIT;
        loop {
            let state = self.server.state();
            if matches!(state, State::Done { .. }) {
                return state;
            }
            assert!(Instant::now() < until, "the job did not end: {state:?}");
            std::thread::yield_now();
        }
    }

    /// The entries of the chained log `name` in the state directory.
    pub fn file(&self, name: &str) -> String {
        let text = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
            &self.state_dir(),
            name,
        ))
        .unwrap_or_default();
        curvyo_connector_core::log_chain::entries(&text)
    }

    /// The owner's app opens a channel and is told who it is.
    pub fn owner_channel(&mut self) {
        connector_online(&self.cloud, &identity(K));
        self.app.open("Marc's browser");
        let told = self.app.wait_for("Authenticated", |m| {
            matches!(m, Message::Authenticated { .. })
        });
        assert!(matches!(
            told,
            Message::Authenticated { role: Role::Owner, ref client_name } if client_name.starts_with("Marc's browser (")
        ));
    }

    /// The tablet, admitted once the relay read its `AddMember`, with its channel authenticated.
    pub fn tablet_channel(&mut self) -> App {
        self.app.add(&identity(TABLET), RoomRole::Member);
        let until = Instant::now() + WAIT;
        let mut tablet = loop {
            if let Some(app) = App::try_enter(&self.cloud, identity(TABLET), &identity(K)) {
                break app;
            }
            assert!(Instant::now() < until, "the tablet is never admitted");
        };
        tablet.open("Tablet");
        tablet.wait_for("Authenticated", |m| {
            matches!(m, Message::Authenticated { .. })
        });
        tablet
    }

    /// The number of entries `cloud/keyring.bin` holds.
    pub fn keyring_records(&self) -> usize {
        curvyo_connector_io::cloud::keyring_store::load(&self.state_dir())
            .unwrap()
            .len()
    }

    /// Sends the job through the owner's app, starts it and waits until it runs past `MID_JOB`;
    /// the mark of the machine's stream before the start.
    pub fn start_through_cloud(&mut self, id: Uuid) -> usize {
        assert!(matches!(
            send_through(&mut self.app, id, JOB, false),
            Message::JobAccepted { .. }
        ));
        let mark = self.mark();
        self.app.send(&Message::Start { job_id: id });
        super::wait_for(&mut self.owner, |s| {
            state_of(s) == State::Running && super::line_of(s) >= MID_JOB
        });
        mark
    }
}

/// The identity `Rotated.identity_next` and `Welcome.rotation_next` name (128 hex).
pub fn identity_of(hex: &str) -> curvyo_crypto_core::Identity {
    let bytes: [u8; 64] = curvyo_connector_io::hex::decode(hex)
        .unwrap()
        .try_into()
        .unwrap();
    curvyo_crypto_core::Identity::from_bytes(&bytes)
}

impl Bench {
    /// The owner rotates on the LAN (allowed while a job runs, J12); the next cloud identity.
    /// [`Self::token`] becomes the fresh token.
    pub fn rotate(&mut self) -> curvyo_crypto_core::Identity {
        let rotated = self.owner.request(&Message::Rotate, deadline()).unwrap();
        let Message::Rotated {
            identity_next: Some(next),
            token: Some(token),
            ..
        } = rotated
        else {
            panic!("{rotated:?}");
        };
        self.token = Token::from_hex(token.expose()).unwrap();
        identity_of(&next)
    }

    /// The owner's app, an admin, opens a channel, reads the next identity from the connector's
    /// `Welcome` (adrs.md §d.2.9) and moves the room to it: `AddMember{next}`, then
    /// `RemoveMember{old}`.
    pub fn move_room(&mut self, next: curvyo_crypto_core::Identity) {
        self.app.open("Marc's browser");
        let welcome = self
            .app
            .wait_for("Welcome", |m| matches!(m, Message::Welcome { .. }));
        let Message::Welcome {
            cloud: Some(cloud), ..
        } = welcome
        else {
            panic!("{welcome:?}");
        };
        assert_eq!(identity_of(cloud.rotation_next.as_deref().unwrap()), next);
        self.app
            .write(curvyo_crypto_core::keyring::Payload::AddMember {
                identity: next,
                role: RoomRole::Member,
                wraps: Vec::new(),
            });
        self.app
            .write(curvyo_crypto_core::keyring::Payload::RemoveMember {
                member: identity(K).identity().member,
            });
    }
}

/// Sends `text` through `app`'s channel as `job_id` (`cut`: only half its chunks); the
/// connector's answer to it.
pub fn send_through(app: &mut App, job_id: Uuid, text: &str, cut: bool) -> Message {
    let (submit, chunks) = job_messages(
        job_id,
        JobShape::laser(JobKind::Job),
        None,
        &[],
        "lid.gcode",
        text,
    );
    app.send(&submit);
    let take = if cut { chunks.len() / 2 } else { chunks.len() };
    for chunk in chunks.into_iter().take(take) {
        app.send(&chunk);
    }
    app.wait_for("the job's answer", |m| match m {
        Message::JobAccepted { job_id: id, .. } | Message::JobRejected { job_id: id, .. } => {
            *id == job_id
        }
        _ => false,
    })
}

pub fn job_id(n: u128) -> Uuid {
    Uuid::from_u128(0x5eed_0000_0000_4000_8000_0000_0000_0000 | n)
}

/// The LAN golden: the owner sends and starts the job on the LAN, undisturbed.
pub fn golden() -> Vec<String> {
    let mut bench = Bench::new(true);
    let job = bench.owner.send_job("lid.gcode", JOB, deadline()).unwrap();
    let mark = bench.mark();
    bench
        .owner
        .send(&Message::Start { job_id: job.job_id })
        .unwrap();
    assert_eq!(bench.until_done(), COMPLETED);
    let lines = bench.lines_since(mark);
    assert!(lines.len() > 200, "the job's lines reached the machine");
    lines
}
