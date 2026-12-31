//! `specs/0173` slice 1, criteria 1 to 10: the connector drives the GRBL simulator over a TCP
//! socket on 127.0.0.1 exactly as over a pty. Waiting is by status, never by sleep; the
//! connector's limits are shortened.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use common::grbl_sim::{GrblSim, SimConfig};
use common::pty_link::PtySim;
use common::service::{fake_config, service};
use common::tcp_sim::TcpSim;
use common::{WAIT, line_of, state_of, wait_for, wait_state};
use curvyo_connector_core::{
    ConnectorConfig, ControllerConfig, ErrorCode, JobResult, Message, State,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, connect, open_paired};
use curvyo_connector_io::config_file;
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{ControllerChoice, SerialSettings, TcpSettings};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::{RunningServer, ServerConfig};

const CUT_LINE: &str =
    include_str!("../../curvyo-laser-core/tests/fixtures/output/grbl/cut_line.gcode");

fn timing() -> Timing {
    Timing {
        retry: Duration::from_millis(100),
        identify: Duration::from_secs(2),
        loss: Duration::from_secs(1),
        hold: Duration::from_secs(1),
        banner: Duration::from_secs(1),
        poll_fast: Duration::from_millis(50),
        poll_slow: Duration::from_millis(200),
        connect: Duration::from_millis(500),
        write: Duration::from_millis(500),
        ..Timing::default()
    }
}

fn homing_sim() -> GrblSim {
    GrblSim::new(SimConfig {
        homing_lock: true,
        ..SimConfig::default()
    })
}

fn sim() -> GrblSim {
    GrblSim::new(SimConfig {
        steps_per_motion: 400,
        decel_steps: 10,
        ..SimConfig::default()
    })
}

struct Rig {
    server: RunningServer,
    dir: tempfile::TempDir,
    address: String,
    notices: std::sync::mpsc::Receiver<String>,
    record: curvyo_connector_io::record::PairingRecord,
}

fn rig(choice: ControllerChoice) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let server = RunningServer::start(&ServerConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: dir.path().join("state"),
        controller: choice,
        require_local_start: false,
        connector_name: "Test connector".to_owned(),
        issue_code: false,
    })
    .unwrap();
    let notices = server.take_notices().unwrap();
    let address = server.addr().to_string();
    let record = connect(&address, PinMode::Capture, CONNECT_TIMEOUT)
        .unwrap()
        .pair(
            &server.current_code().unwrap(),
            "Laptop",
            Instant::now() + WAIT,
        )
        .unwrap();
    Rig {
        server,
        dir,
        address,
        notices,
        record,
    }
}

fn tcp(host: &str, port: u16) -> ControllerChoice {
    ControllerChoice::Tcp(TcpSettings {
        host: host.to_owned(),
        port,
        spindle: false,
        timing: timing(),
    })
}

impl Rig {
    fn open(&self) -> (Connection, Message) {
        let r = &self.record;
        open_paired(&self.address, r.spki, &r.token, CONNECT_TIMEOUT).unwrap()
    }

    fn file(&self, name: &str) -> String {
        std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
            &self.dir.path().join("state"),
            name,
        ))
        .unwrap_or_default()
    }
}

fn detail_of(status: &Message) -> Option<String> {
    match status {
        Message::Status { detail, .. } => detail.clone(),
        _ => None,
    }
}

/// `first` if it satisfies `done` already, else the first later status that does.
fn settle(c: &mut Connection, first: &Message, done: impl Fn(&Message) -> bool) -> Message {
    if done(first) {
        first.clone()
    } else {
        wait_for(c, done)
    }
}

fn is_idle(s: &Message) -> bool {
    state_of(s) == State::Idle
}

fn start_job(c: &mut Connection) -> curvyo_connector_io::Uuid {
    let job = c
        .send_job("cut_line.gcode", CUT_LINE, Instant::now() + WAIT)
        .unwrap();
    wait_state(c, State::Ready);
    c.send(&Message::Start { job_id: job.job_id }).unwrap();
    job.job_id
}

/// The scripted session: a job that runs to Completed.
fn run_job(c: &mut Connection) {
    start_job(c);
    wait_state(
        c,
        State::Done {
            result: JobResult::Completed,
        },
    );
}

#[test]
fn c1_c2_c10_idle_status_the_same_bytes_as_over_a_pty_and_no_address_in_the_logs() {
    // Over the pty.
    let pty_dir = tempfile::tempdir().unwrap();
    let link = pty_dir.path().join("ttyGRBL");
    let pty = PtySim::plug(sim(), &link);
    let serial = rig(ControllerChoice::Serial(SerialSettings {
        port: link.to_str().unwrap().to_owned(),
        baud: 115_200,
        spindle: false,
        timing: timing(),
        cutter: None,
    }));
    let (mut c, first) = serial.open();
    if state_of(&first) != State::Idle {
        wait_state(&mut c, State::Idle);
    }
    run_job(&mut c);
    let over_pty = pty.sim.lock().unwrap().lines.clone();

    // Over the socket, named "localhost" so that no log may contain it.
    let machine = TcpSim::start(sim());
    let net = rig(tcp("localhost", machine.port));
    let (mut c, first) = net.open();
    if state_of(&first) != State::Idle {
        let idle = wait_state(&mut c, State::Idle);
        assert_eq!(detail_of(&idle), None);
    }
    let (c2, _) = net.open();
    let info = c2.greeting.controller.clone().unwrap();
    assert_eq!(
        (info.name.as_str(), info.firmware.as_str()),
        ("GRBL", "1.1h")
    );
    // Nobody is told where it is plugged in (`specs/0177` criterion 22).
    assert_eq!(info.port, None);
    assert_eq!(info.baud, None);
    drop(c2);
    run_job(&mut c);
    let over_tcp = machine.sim.lock().unwrap().lines.clone();
    assert_eq!(over_tcp, over_pty, "no line differs");
    assert!(!machine.sim.lock().unwrap().laser_lit());
    {
        let sim = machine.sim.lock().unwrap();
        assert!(sim.faults.is_empty(), "{:?}", sim.faults);
    }

    net.server.close();
    for text in [net.file("jobs.log"), net.file("admin.log")] {
        assert!(!text.contains("localhost"), "{text}");
    }
    for line in net.notices.try_iter() {
        assert!(!line.contains("localhost"), "{line}");
    }
    serial.server.close();
}

#[test]
fn c3_c4_a_closed_connection_ends_the_job_safely_and_the_connector_comes_back() {
    let machine = TcpSim::start(sim());
    let net = rig(tcp("127.0.0.1", machine.port));
    let (mut c, first) = net.open();
    settle(&mut c, &first, is_idle);
    start_job(&mut c);
    let running = wait_for(&mut c, |s| {
        state_of(s) == State::Running && line_of(s) >= 10
    });
    // The machine goes away and stays away: no further line reaches it.
    machine.refuse();
    let lost = wait_state(&mut c, State::NoController);
    let text = detail_of(&lost).unwrap();
    assert!(text.starts_with("Lost the controller at line "), "{text}");
    assert!(line_of(&running) <= 12);
    let lines_at_loss = machine.sim.lock().unwrap().lines.len();
    let log = net.file("jobs.log");
    assert!(log.contains("\tFailed: controller lost at line "), "{log}");
    assert_eq!(machine.sim.lock().unwrap().lines.len(), lines_at_loss);
    // It comes back: Idle again, the job is never resumed.
    {
        // GRBL's planner runs out while the link is down (no software can undo that).
        let mut sim = machine.sim.lock().unwrap();
        while sim.planner_busy() {
            sim.step();
        }
    }
    machine.accept_again();
    let back = wait_state(&mut c, State::Idle);
    let Message::Status { job, .. } = back else {
        panic!()
    };
    assert!(job.is_none());
    net.server.close();
}

#[test]
fn c5_an_unreachable_port_leaves_the_connector_running_and_retrying() {
    let machine = TcpSim::start(sim());
    machine.refuse();
    // Let the listener close before the connector's first try.
    std::thread::sleep(Duration::from_millis(50));
    let net = rig(tcp("127.0.0.1", machine.port));
    let (mut c, first) = net.open();
    let status = settle(&mut c, &first, |s| {
        detail_of(s).is_some_and(|d| d.starts_with("Cannot reach 127.0.0.1:"))
    });
    assert_eq!(state_of(&status), State::NoController);
    assert!(detail_of(&status).unwrap().ends_with("connection refused"));
    let seen: Vec<String> = {
        std::thread::sleep(Duration::from_millis(450));
        net.notices.try_iter().collect()
    };
    // One terminal line per kind of problem, not one per try, and none with the address.
    assert_eq!(
        seen.iter()
            .filter(|l| l.starts_with("Cannot reach the network machine"))
            .count(),
        1,
        "{seen:?}"
    );
    assert!(seen.iter().all(|l| !l.contains("127.0.0.1")), "{seen:?}");
    assert!(
        seen.iter()
            .any(|l| l == "Trying the network machine again every 0.1 s")
    );
    machine.accept_again();
    wait_for(&mut c, is_idle);
    net.server.close();
}

#[test]
fn c6_a_connect_that_does_not_answer_gives_up_and_reports() {
    // TEST-NET-1 is never routed: the connect hangs or fails at once, depending on the host.
    let net = rig(tcp("192.0.2.1", 23));
    let (mut c, first) = net.open();
    let status = settle(&mut c, &first, |s| {
        detail_of(s).is_some_and(|d| d.starts_with("Cannot reach 192.0.2.1:23: "))
    });
    assert_eq!(state_of(&status), State::NoController);
    net.server.close();
}

#[test]
fn c3_a_silent_link_is_a_lost_controller_by_the_watchdog() {
    let machine = TcpSim::start(sim());
    let net = rig(tcp("127.0.0.1", machine.port));
    let (mut c, first) = net.open();
    settle(&mut c, &first, is_idle);
    machine.go_silent();
    let lost = wait_state(&mut c, State::NoController);
    assert_eq!(state_of(&lost), State::NoController);
    net.server.close();
}

fn tcp_config(port: u16, require_home: bool) -> ConnectorConfig {
    let mut config = fake_config(20);
    config.format = 3;
    config.machines[0].require_home = require_home;
    config.machines[0].controller = ControllerConfig::GrblTcp {
        host: "127.0.0.1".to_owned(),
        port: u32::from(port),
        spindle: false,
        homing_timeout_s: 120,
    };
    config
}

#[test]
fn c8_c9_require_home_and_the_job_queue_work_as_for_serial_and_the_file_round_trips() {
    let machine = TcpSim::start(homing_sim());
    let service = service();
    let mut owner = service.insecure();
    let answer = service.apply(&mut owner, tcp_config(machine.port, true));
    let Message::ConfigApplied {
        token: Some(token), ..
    } = answer
    else {
        panic!("{answer:?}");
    };
    let token = curvyo_connector_io::token::Token::from_hex(token.expose()).unwrap();
    let mut owner = service.login(&token);
    loop {
        owner.send(&Message::GetStatus).unwrap();
        let status = wait_for(&mut owner, |_| true);
        if is_idle(&status) {
            break;
        }
        if state_of(&status) == State::Alarm {
            // `$22=1` locks the machine at power-up.
            owner.send(&Message::Unlock).unwrap();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let job = owner
        .send_job("cut_line.gcode", CUT_LINE, Instant::now() + WAIT)
        .unwrap();
    wait_state(&mut owner, State::Ready);
    let refused = owner
        .request(
            &Message::Start { job_id: job.job_id },
            Instant::now() + WAIT,
        )
        .unwrap();
    assert!(
        matches!(
            refused,
            Message::Error {
                code: ErrorCode::HomeRequired,
                ..
            }
        ),
        "{refused:?}"
    );
    owner.send(&Message::Home).unwrap();
    wait_state(&mut owner, State::Homing);
    wait_for(&mut owner, |s| {
        state_of(s) == State::Ready && matches!(s, Message::Status { homed: true, .. })
    });
    owner.send(&Message::Start { job_id: job.job_id }).unwrap();
    wait_for(&mut owner, |s| {
        state_of(s)
            == State::Done {
                result: JobResult::Completed,
            }
    });
    // The file on disk has the current format although the first write said what it said (NT4), and reads back.
    let text = service.file("connector.toml");
    assert!(text.starts_with("format = 12\n"), "{text}");
    assert!(text.contains("kind = \"grbl-tcp\""), "{text}");
    let parsed = config_file::parse(&text).unwrap();
    assert_eq!(config_file::to_text(&parsed), text);
    // `GetConfig` answers the same configuration.
    let answer = owner
        .request(&Message::GetConfig, Instant::now() + WAIT)
        .unwrap();
    let Message::Config { config } = answer else {
        panic!("{answer:?}")
    };
    assert_eq!(config_file::to_text(&config), text);
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/config/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn c7_c9_the_toml_golden_and_the_refusals_name_the_key() {
    let config = config_file::parse(&fixture("connector_grbl_tcp.toml")).unwrap();
    assert!(!config.advertise);
    assert_eq!(
        config_file::to_text(&config),
        fixture("v12/connector_grbl_tcp.toml")
    );
    let head = "format = 3\nname = \"a\"\n[controller]\nkind = \"grbl-tcp\"\n";
    for (extra, key) in [
        ("host = \"\"\nport = 23\n", "controller.host"),
        ("host = \"h\"\nport = 0\n", "controller.port"),
        ("host = \"h\"\nport = 65536\n", "controller.port"),
        ("host = \"h\"\nport = 23\nbaud = 9600\n", "baud"),
    ] {
        let error = config_file::parse(&format!("{head}{extra}"))
            .unwrap_err()
            .to_string();
        assert!(error.contains(key), "{error}");
    }
    let serial = "format = 3\nname = \"a\"\n[controller]\nkind = \"grbl-serial\"\nport = \"/dev/x\"\nhost = \"h\"\n";
    assert!(
        config_file::parse(serial)
            .unwrap_err()
            .to_string()
            .contains("host")
    );
}
