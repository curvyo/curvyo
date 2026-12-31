//! A socket without this app's client, which speaks to one machine: here every request names its
//! machine and every event says whose it is (`specs/0177`).
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::net::TcpStream;
use std::sync::Arc;
use std::time::Instant;

use curvyo_connector_core::{
    ClientKind, Dialect, JobKind, JobMode, MachineId, MachineSummary, Message, PROTOCOL_VERSION,
    State,
};
use curvyo_connector_io::Uuid;
use curvyo_connector_io::frames::{Frame, Named, decode_named, encode_named};
use curvyo_connector_io::pin_verifier::{PinMode, PinVerifier};
use curvyo_connector_io::token::Token;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, StreamOwned};
use tungstenite::WebSocket;

use super::{WAIT, line_of, state_of};

pub type Raw = WebSocket<StreamOwned<ClientConnection, TcpStream>>;

/// A socket without this app's client: what another program would send.
pub fn raw(address: &str) -> Raw {
    let stream = TcpStream::connect(address).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    let config = ClientConfig::builder_with_provider(Arc::new(
        curvyo_connector_io::server_tls::ring_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])
    .unwrap()
    .dangerous()
    .with_custom_certificate_verifier(PinVerifier::new(PinMode::Capture))
    .with_no_client_auth();
    let tls = ClientConnection::new(
        Arc::new(config),
        ServerName::try_from("curvyo-connector").unwrap(),
    )
    .unwrap();
    let url = format!("wss://{address}/connector");
    tungstenite::client(url, StreamOwned::new(tls, stream))
        .unwrap()
        .0
}

fn sha256(text: &str) -> String {
    use sha2::Digest as _;
    use std::fmt::Write as _;
    sha2::Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// A logged-in client of every machine, following their events.
pub struct AllMachines {
    socket: Raw,
    /// As the login listed them.
    pub listed: Vec<MachineSummary>,
}

impl AllMachines {
    /// Logs in with `token` and follows every machine.
    #[track_caller]
    pub fn open(address: &str, token: &Token) -> Self {
        Self::open_as(ClientKind::App, address, token)
    }

    #[track_caller]
    pub fn open_as(kind: ClientKind, address: &str, token: &Token) -> Self {
        let mut client = Self {
            socket: raw(address),
            listed: Vec::new(),
        };
        client.hello(kind);
        client.send(
            None,
            &Message::Auth {
                token: token.to_hex().to_string(),
                member: None,
            },
        );
        client.listed = client.list();
        for id in client.ids() {
            client.send(Some(id), &Message::GetStatus);
        }
        client
    }

    /// Greeted without a login: a connector that waits for its setup takes `ApplyConfig` here.
    #[track_caller]
    pub fn fresh(address: &str) -> Self {
        let mut client = Self {
            socket: raw(address),
            listed: Vec::new(),
        };
        client.hello(ClientKind::Ctl);
        client
    }

    fn hello(&mut self, kind: ClientKind) {
        self.send(
            None,
            &Message::Hello {
                protocol: PROTOCOL_VERSION,
                software: kind.software().into(),
                version: "1".into(),
                client_name: None,
                keyring_heads: Vec::new(),
            },
        );
    }

    pub fn ids(&self) -> Vec<MachineId> {
        self.listed.iter().map(|m| m.id).collect()
    }

    pub fn send(&mut self, machine: Option<MachineId>, message: &Message) {
        let text = encode_named(&Frame::Core(message.clone()), machine).unwrap();
        self.socket.send(tungstenite::Message::text(text)).unwrap();
    }

    /// The next message `want` takes; the ones before it are dropped.
    #[track_caller]
    pub fn next(
        &mut self,
        want: impl Fn(Option<MachineId>, &Message) -> bool,
    ) -> (Option<MachineId>, Message) {
        let deadline = Instant::now() + WAIT;
        let mut last = None;
        while Instant::now() < deadline {
            let tungstenite::Message::Text(text) = self.socket.read().unwrap() else {
                continue;
            };
            let Named { machine, frame } = decode_named(text.as_str()).unwrap();
            let Frame::Core(message) = frame else {
                continue;
            };
            if want(machine, &message) {
                return (machine, message);
            }
            last = Some(message);
        }
        panic!("not told; the last was {last:?}");
    }

    /// The next `Machines`: the login's, or a later one.
    #[track_caller]
    pub fn list(&mut self) -> Vec<MachineSummary> {
        match self.next(|_, m| matches!(m, Message::Machines { .. })).1 {
            Message::Machines { machines } => machines,
            _ => unreachable!(),
        }
    }

    /// The answer of `machine` that is no status and no list.
    #[track_caller]
    pub fn ask(&mut self, machine: MachineId, message: &Message) -> Message {
        self.send(Some(machine), message);
        self.next(|from, m| {
            from == Some(machine)
                && !matches!(
                    m,
                    Message::Status { .. } | Message::JobList { .. } | Message::Welcome { .. }
                )
        })
        .1
    }

    /// The refusal of `message`, whichever machine it names.
    #[track_caller]
    pub fn refused(&mut self, machine: Option<MachineId>, message: &Message) -> Message {
        self.send(machine, message);
        self.next(|_, m| matches!(m, Message::Error { .. })).1
    }

    /// The answer to a message about the connector.
    #[track_caller]
    pub fn ask_connector(&mut self, message: &Message) -> Message {
        self.send(None, message);
        self.next(|from, m| {
            from.is_none()
                && !matches!(
                    m,
                    Message::Hello { .. } | Message::Machines { .. } | Message::Welcome { .. }
                )
        })
        .1
    }

    /// The first status of `machine` from now on that `want` takes.
    #[track_caller]
    pub fn status(&mut self, machine: MachineId, want: impl Fn(&Message) -> bool) -> Message {
        self.send(Some(machine), &Message::GetStatus);
        self.next(|from, m| from == Some(machine) && matches!(m, Message::Status { .. }) && want(m))
            .1
    }

    #[track_caller]
    pub fn wait_state(&mut self, machine: MachineId, state: State) -> Message {
        self.status(machine, |s| state_of(s) == state)
    }

    /// `machine` runs, and its job gets on from here.
    #[track_caller]
    pub fn gets_on(&mut self, machine: MachineId) {
        let now = self.status(machine, |_| true);
        assert_eq!(state_of(&now), State::Running, "{now:?}");
        let line = line_of(&now);
        let later = self.status(machine, |s| {
            state_of(s) != State::Running || line_of(s) > line
        });
        assert_eq!(state_of(&later), State::Running, "{later:?}");
    }

    /// Sends a job to `machine`; its id.
    #[track_caller]
    pub fn submit(&mut self, machine: MachineId, name: &str, text: &str) -> Uuid {
        self.announce(machine, (name, JobKind::Job, false), JobMode::Laser, text)
    }

    /// Starts a looped frame on `machine` that it now runs; its id.
    #[track_caller]
    pub fn frame_loop(&mut self, machine: MachineId, text: &str) -> Uuid {
        let job_id = self.announce(
            machine,
            ("Frame", JobKind::Frame, true),
            JobMode::Laser,
            text,
        );
        self.wait_state(machine, State::Framing);
        job_id
    }

    /// Sends a job of `mode`; its id.
    pub fn submit_as(&mut self, machine: MachineId, mode: JobMode, text: &str) -> Uuid {
        self.announce(machine, ("job", JobKind::Job, false), mode, text)
    }

    fn announce(
        &mut self,
        machine: MachineId,
        (name, kind, looped): (&str, JobKind, bool),
        mode: JobMode,
        text: &str,
    ) -> Uuid {
        let job_id = curvyo_connector_io::job_send::new_job_id().unwrap();
        self.send(
            Some(machine),
            &Message::SubmitJob {
                job_id,
                name: name.into(),
                kind,
                dialect: Dialect::Gcode,
                mode: Some(mode),
                bytes: text.len() as u64,
                step_um: None,
                tools: Vec::new(),
                looped,
                replaces: None,
                sha256: sha256(text),
            },
        );
        self.send(
            Some(machine),
            &Message::JobChunk {
                job_id,
                index: 0,
                text: text.into(),
            },
        );
        job_id
    }

    /// Runs a job on `machine` until its first lines are through; its id.
    #[track_caller]
    pub fn run(&mut self, machine: MachineId, name: &str, text: &str) -> Uuid {
        let job_id = self.submit(machine, name, text);
        self.wait_state(machine, State::Ready);
        self.send(Some(machine), &Message::Start { job_id });
        self.status(machine, |s| {
            state_of(s) == State::Running && line_of(s) >= 3
        });
        job_id
    }
}
