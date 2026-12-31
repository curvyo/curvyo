//! One login at a time and the machine each profile holds, against a connector with two machines
//! (`specs/0177` criteria 20, 21, 40, 41, MM12).
#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::mpsc;

use curvyo_connector_core::{
    ConfigEdit, ConnectorConfig, ConnectorMachine, ControllerConfig, JobKind, LogLevel, State,
};
use curvyo_connector_io::client::connect;
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};
use curvyo_connector_io::token::Token;

use super::*;
use crate::connector::job_state;

const WAIT: Duration = Duration::from_secs(20);

fn deadline() -> Instant {
    Instant::now() + WAIT
}

/// A connector on the network with one simulated machine for each name, and its owner's pairing.
pub(crate) struct Shop {
    pub(crate) server: RunningServer,
    pub(crate) dir: tempfile::TempDir,
    pub(crate) record: PairingRecord,
    pub(crate) machines: Vec<MachineId>,
}

impl Shop {
    pub(crate) fn new(names: &[&str]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let server = RunningServer::start_service(&ServiceConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            state_dir: dir.path().to_owned(),
            host_name: "shop".into(),
            timing: ServerTiming::default(),
            hooks: None,
        })
        .unwrap();
        let address = server.addr().to_string();
        let mut setup = connect(&address, PinMode::Capture, CONNECT_TIMEOUT).unwrap();
        let machine = |name: &&str| ConnectorMachine {
            id: None,
            name: (*name).to_owned(),
            require_home: false,
            fixed: false,
            controller: ControllerConfig::Fake {
                lines_per_second: 20,
                alarm_at_line: None,
                spindle: false,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
        };
        let config = ConnectorConfig {
            format: 1,
            name: "Shop".into(),
            owner: None,
            listen: None,
            log_level: LogLevel::Info,
            advertise: false,
            machines: names.iter().map(machine).collect(),
        };
        let client_name = "app@test".into();
        let answer = setup.request(
            &Message::ApplyConfig {
                config,
                client_name,
            },
            deadline(),
        );
        let Ok(Message::ConfigApplied {
            token: Some(token), ..
        }) = answer
        else {
            panic!("{answer:?}");
        };
        let record = PairingRecord {
            spki: server.spki(),
            token: Token::from_hex(token.expose()).unwrap(),
            connector_name: "Shop".into(),
        };
        let listed = test_links::logged_in(&address, 0, &record, &|_| {}).unwrap();
        Self {
            machines: listed.machines.iter().map(|m| m.id).collect(),
            server,
            dir,
            record,
        }
    }

    pub(crate) fn address(&self) -> String {
        self.server.addr().to_string()
    }

    fn copy(&self) -> PairingRecord {
        PairingRecord::from_bytes(&self.record.to_bytes()).unwrap()
    }
}

fn wait_for(connection: &mut Connection, want: State) {
    loop {
        let message = connection.recv_message(deadline()).unwrap();
        if matches!(message, Message::Status { state, .. } if state == want) {
            return;
        }
    }
}

/// Criterion 20: two profiles on one connector, each with a job on its machine; a Stop for one,
/// pressed while another login holds the gate, ends only that one.
#[test]
fn c20_a_stop_passes_the_gate_and_stops_its_own_machine_only() {
    let shop = Shop::new(&["Laser", "Router"]);
    let address = shop.address();
    let gates = Gates::default();
    let route = Route {
        address: &address,
        default_port: 0,
        stored: &|| Some(shop.copy()),
        keep: &|_| {},
    };
    let job = "G21\n".repeat(4000);
    let mut running: Vec<_> = shop
        .machines
        .iter()
        .map(|&machine| {
            let (mut profile, _) = route.open(&gates, Turn::Wait, Some(machine)).unwrap();
            let sent = profile.send_job("job", &job, deadline()).unwrap();
            assert_eq!(profile.machine(), Some(machine));
            let start = Message::Start {
                job_id: sent.job_id,
            };
            profile.send(&start).unwrap();
            wait_for(&mut profile, State::Running);
            profile
        })
        .collect();

    let gate = gates.of(shop.record.spki);
    let held = gate.lock().unwrap();
    let laser = Some(shop.machines[0]);
    let (mut pressed, status) = route.open(&gates, Turn::AtOnce, laser).unwrap();
    pressed.command(&Message::Stop, job_state(&status)).unwrap();
    drop(held);
    let (_, laser) = route.open(&gates, Turn::Wait, laser).unwrap();
    assert_ne!(job_state(&laser), State::Running);
    let router = running[1].request(&Message::ReadPoints, deadline());
    assert!(router.is_ok(), "{router:?}");
    let (_, router) = route
        .open(&gates, Turn::Wait, Some(shop.machines[1]))
        .unwrap();
    assert_eq!(job_state(&router), State::Running);
}

/// Criteria 21, 41: no machine picked is said without a dial; a removed one after the list.
#[test]
fn c21_c41_a_profile_without_its_machine_sends_nothing() {
    let shop = Shop::new(&["Laser", "Router"]);
    let address = shop.address();
    let gates = Gates::default();
    let route = Route {
        address: &address,
        default_port: 0,
        stored: &|| Some(shop.copy()),
        keep: &|_| {},
    };
    let nowhere = Route {
        stored: &|| panic!("nothing is dialled without a machine"),
        ..route
    };
    let unpicked = nowhere.open(&gates, Turn::Wait, None).map(|_| ());
    assert_eq!(unpicked, Err(ClientError::NoMachinePicked));

    let mut owner = route.log_in(&gates, Turn::Wait).unwrap();
    let edits = vec![ConfigEdit::Remove {
        id: shop.machines[0],
    }];
    let applied = owner.request(&Message::EditConfig { edits }, deadline());
    assert!(matches!(applied, Ok(Message::ConfigApplied { .. })));
    let gone = route.open(&gates, Turn::Wait, Some(shop.machines[0]));
    assert_eq!(gone.map(|_| ()), Err(ClientError::MachineRemoved));
}

/// MM12: a connection refused for the limit per address is dialled again. A proxy closes the
/// first one, as the connector does, and lets the second through.
#[test]
fn a_dial_closed_before_the_greeting_is_tried_again() {
    let shop = Shop::new(&["Laser"]);
    let inner = shop.server.addr();
    let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = proxy.local_addr().unwrap().to_string();
    let (closed, seen) = mpsc::channel();
    std::thread::spawn(move || {
        drop(proxy.accept().unwrap());
        closed.send(()).unwrap();
        let (outside, _) = proxy.accept().unwrap();
        let inside = TcpStream::connect(inner).unwrap();
        let back = (inside.try_clone().unwrap(), outside.try_clone().unwrap());
        std::thread::spawn(move || pump(back.0, back.1));
        pump(outside, inside);
    });
    let opened = test_links::first_machine(&address, 0, &shop.record);
    assert!(opened.is_ok(), "{:?}", opened.map(|_| ()));
    seen.try_recv().expect("the first dial was closed");
}

pub(crate) fn pump(mut from: TcpStream, mut to: TcpStream) {
    let mut buffer = [0; 4096];
    while let Ok(n @ 1..) = from.read(&mut buffer) {
        if to.write_all(&buffer[..n]).is_err() {
            break;
        }
    }
    let _ = to.shutdown(Shutdown::Both);
}

/// A frame is a job of its own kind: it names the profile's machine too.
#[test]
fn c20_a_frame_goes_to_the_profiles_machine() {
    let shop = Shop::new(&["Laser", "Router"]);
    let address = shop.address();
    let mut router = test_links::logged_in(&address, 0, &shop.record, &|_| {}).unwrap();
    router.pick(shop.machines[1], deadline()).unwrap();
    let id = curvyo_connector_io::job_send::new_job_id().unwrap();
    let frame = "G21\nG90\nM5\nG1 X5.000 Y0.000 F3000 S0\n";
    router
        .send_kind(id, JobKind::Frame, "Frame", frame, deadline())
        .unwrap();
    let (_, laser) = test_links::first_machine(&address, 0, &shop.record).unwrap();
    assert!(matches!(laser, Message::Status { frame_id: None, .. }));
}
