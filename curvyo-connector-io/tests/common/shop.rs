//! A configured connector with the machines of a test, driven by GRBL simulators over TCP, and an
//! owner's and a member's token (`specs/0177`).
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::os::unix::fs::PermissionsExt as _;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, ErrorCode, MachineId, Message, Role, State,
};
use curvyo_connector_io::config_file;
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hooks::HookFolders;
use curvyo_connector_io::server::{RunningServer, ServerError, ServerTiming, ServiceConfig};
use curvyo_connector_io::token::Token;

use super::grbl_sim::{GrblSim, SimConfig};
use super::raw_client::AllMachines;
use super::service::{fake_config, service, service_config};
use super::tcp_sim::TcpSim;

/// Lines enough to outlast every wait of a test.
pub fn long_job() -> String {
    format!(
        "G21\nG90\nM4 S0\n{}M5\n",
        "G1 X10 Y5 F6000 S500\nG1 X20 Y5 F6000 S500\n".repeat(1000)
    )
}

pub fn machine(name: &str, controller: ControllerConfig) -> ConnectorMachine {
    ConnectorMachine {
        name: name.into(),
        controller,
        ..fake_config(20).machines.remove(0)
    }
}

pub fn grbl(sim: &TcpSim) -> ControllerConfig {
    ControllerConfig::GrblTcp {
        host: "127.0.0.1".into(),
        port: u32::from(sim.port),
        spindle: false,
        homing_timeout_s: 60,
    }
}

pub fn sim() -> TcpSim {
    TcpSim::start(GrblSim::new(SimConfig {
        steps_per_motion: 4,
        ..SimConfig::default()
    }))
}

/// A configured connector with the machines of a test, and an owner's token.
pub struct Shop {
    pub server: RunningServer,
    pub dir: tempfile::TempDir,
    pub hooks: tempfile::TempDir,
    pub owner: Token,
    pub member: Token,
    pub notices: Receiver<String>,
}

/// A folder with an add-on hook (`record`) and an input hook that writes its token to `token`
/// and waits for the end of its stdin.
pub fn hook_programs() -> tempfile::TempDir {
    let hooks = tempfile::tempdir().unwrap();
    let dial = format!(
        "#!/bin/sh\nread token\nprintf '%s\\n' \"$token\" > {0}/token.tmp\nmv {0}/token.tmp {0}/token\ncat > /dev/null\n",
        hooks.path().display()
    );
    let record = include_str!("../fixtures/hooks/record");
    for (name, text) in [("dial", dial.as_str()), ("record", record)] {
        let path = hooks.path().join(name);
        std::fs::write(&path, text).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    hooks
}

/// `dir` as a service with `hooks` as its folder for hook programs.
pub fn started(dir: &std::path::Path, hooks: &std::path::Path) -> RunningServer {
    try_start(dir, hooks).unwrap()
}

/// The same, or why it does not start.
pub fn try_start(
    dir: &std::path::Path,
    hooks: &std::path::Path,
) -> Result<RunningServer, ServerError> {
    let folders = HookFolders::only(hooks, dir).unwrap();
    RunningServer::start_service(&ServiceConfig {
        timing: ServerTiming {
            serial: Timing {
                retry: Duration::from_millis(50),
                loss: Duration::from_secs(1),
                poll_fast: Duration::from_millis(20),
                poll_slow: Duration::from_millis(50),
                ..Timing::default()
            },
            ..ServerTiming::default()
        },
        hooks: Some((folders, Duration::from_secs(5))),
        ..service_config(dir, Duration::from_mins(30))
    })
}

impl Shop {
    /// Paired with one machine as every connector is, then started with `machines` in its file.
    pub fn new(machines: Vec<ConnectorMachine>) -> Self {
        let first = service();
        let (mut owner, token) = first.setup(20);
        let (member, _) = first.pair(&mut owner, "Tablet", Role::Member);
        drop(owner);
        let dir = first.dir;
        first.server.close();
        drop(first.server);
        let mut config = config_file::load(dir.path()).unwrap().unwrap();
        config.machines = machines;
        // The folder of the machine it was paired with is no removed machine of this test.
        std::fs::remove_dir_all(dir.path().join("machines")).unwrap();
        config_file::store(dir.path(), &config).unwrap();
        let hooks = hook_programs();
        let server = started(dir.path(), hooks.path());
        let notices = server.take_notices().unwrap();
        Self {
            server,
            dir,
            hooks,
            owner: token,
            member,
            notices,
        }
    }

    pub fn two(a: &TcpSim, b: &TcpSim) -> Self {
        Self::new(vec![machine("Laser", grbl(a)), machine("Plotter", grbl(b))])
    }

    pub fn open(&self, token: &Token) -> AllMachines {
        AllMachines::open(&self.address(), token)
    }

    pub fn address(&self) -> String {
        self.server.addr().to_string()
    }

    pub fn restarted(self) -> Self {
        self.server.close();
        drop(self.server);
        let server = started(self.dir.path(), self.hooks.path());
        let notices = server.take_notices().unwrap();
        Self {
            server,
            dir: self.dir,
            hooks: self.hooks,
            owner: self.owner,
            member: self.member,
            notices,
        }
    }

    pub fn file(&self, id: MachineId, name: &str) -> String {
        let folder = self.dir.path().join("machines").join(id.to_string());
        std::fs::read_to_string(folder.join(name)).unwrap_or_default()
    }

    /// The token the input hook's program was given.
    pub fn hook_token(&self) -> Token {
        let path = self.hooks.path().join("token");
        until("the hook program got its token", || path.exists());
        Token::from_hex(std::fs::read_to_string(path).unwrap().trim()).unwrap()
    }

    pub fn config(&self) -> ConnectorConfig {
        self.server.config().unwrap()
    }
}

pub fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + super::WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The owner's client of a shop, both machines idle.
pub fn idle(shop: &Shop) -> (AllMachines, MachineId, MachineId) {
    let mut client = shop.open(&shop.owner);
    let ids = client.ids();
    let [a, b] = ids[..] else {
        panic!("{ids:?}");
    };
    client.wait_state(a, State::Idle);
    client.wait_state(b, State::Idle);
    (client, a, b)
}

/// The same with a job running on each.
pub fn both_running(shop: &Shop) -> (AllMachines, MachineId, MachineId) {
    let (mut client, a, b) = idle(shop);
    client.run(a, "a.gcode", &long_job());
    client.run(b, "b.gcode", &long_job());
    (client, a, b)
}

pub fn code_of(answer: &Message) -> ErrorCode {
    match answer {
        Message::Error { code, .. } => *code,
        other => panic!("{other:?}"),
    }
}

pub fn text_of(answer: &Message) -> &str {
    match answer {
        Message::Error { message, .. } => message,
        other => panic!("{other:?}"),
    }
}
