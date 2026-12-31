//! `specs/0177` criterion 15 with a made-up device tree: a port keeps its name, two machines never
//! drive one device, and another name for a machine's device is no change of it.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::raw_client::AllMachines;
use common::service::{fake_config, service_config};
use common::shop::{code_of, machine, text_of};
use common::virtual_pty::VirtualPty;
use curvyo_connector_core::{
    ConfigEdit, ConnectorConfig, ControllerConfig, ErrorCode, MachineFields, MachineId, Message,
    Role, State,
};
use curvyo_connector_io::clients::Clients;
use curvyo_connector_io::config_file;
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::ports::Devices;
use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};
use curvyo_connector_io::token::Token;

/// `/dev` and `/sys` of a computer with USB adapters.
struct Tree(tempfile::TempDir);

impl Tree {
    fn new() -> Self {
        let tree = Self(tempfile::tempdir().unwrap());
        for folder in [
            "dev/serial/by-id",
            "dev/serial/by-path",
            "sys/class/tty",
            "sys/usb",
        ] {
            std::fs::create_dir_all(tree.path(folder)).unwrap();
        }
        tree
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn dev(&self, name: &str) -> String {
        self.path("dev").join(name).to_str().unwrap().to_owned()
    }

    fn devices(&self) -> Devices {
        Devices {
            dev: self.path("dev"),
            sys: self.path("sys"),
        }
    }

    /// The adapter `usb` with this serial number behind the device `node`, linked as `by_id` and
    /// `by_path`; the kernel's name of the port is the node's.
    fn adapter(&self, node: &Path, usb: &str, serial: Option<&str>, by_id: &str, by_path: &str) {
        let folder = self.path("sys/usb").join(usb);
        let port = folder.join("1.0/port");
        std::fs::create_dir_all(&port).unwrap();
        std::fs::write(folder.join("idVendor"), "1a86\n").unwrap();
        std::fs::write(folder.join("idProduct"), "7523\n").unwrap();
        if let Some(serial) = serial {
            std::fs::write(folder.join("serial"), format!("{serial}\n")).unwrap();
        }
        let tty = self.path("sys/class/tty").join(node.file_name().unwrap());
        std::fs::create_dir_all(&tty).unwrap();
        symlink(&port, tty.join("device")).unwrap();
        for (kind, name) in [("by-id", by_id), ("by-path", by_path)] {
            let link = self.path("dev/serial").join(kind).join(name);
            // As udev does it: of two adapters with one name, the last one has the link.
            let _ = std::fs::remove_file(&link);
            symlink(node, link).unwrap();
        }
    }

    fn port(&self, name: &str) -> PathBuf {
        let node = self.path("dev").join(name);
        std::fs::write(&node, "").unwrap();
        node
    }
}

#[test]
fn the_name_that_stays_follows_the_adapter() {
    let tree = Tree::new();
    let devices = tree.devices();
    let ports = ["ttyUSB0", "ttyUSB1", "ttyUSB2", "ttyUSB3", "ttyUSB4"].map(|n| tree.port(n));
    tree.adapter(&ports[0], "1-1", Some("A1"), "usb-A1", "pci-1");
    // Without a serial number there is a link by-id all the same, and its twin has the same one.
    tree.adapter(&ports[1], "1-2", None, "usb-plain", "pci-2");
    // Two with one serial number.
    tree.adapter(&ports[2], "1-3", Some("0001"), "usb-0001", "pci-3");
    tree.adapter(&ports[3], "1-4", Some("0001"), "usb-0001", "pci-4");
    let stays = [
        ("ttyUSB0", "serial/by-id/usb-A1"),
        ("serial/by-path/pci-1", "serial/by-id/usb-A1"),
        ("serial/by-id/usb-A1", "serial/by-id/usb-A1"),
        ("ttyUSB1", "serial/by-path/pci-2"),
        ("serial/by-id/usb-plain", "serial/by-path/pci-2"),
        ("ttyUSB2", "serial/by-path/pci-3"),
        ("ttyUSB3", "serial/by-path/pci-4"),
        // No USB adapter, nothing there: as given.
        ("ttyUSB4", "ttyUSB4"),
        ("ttyUSB9", "ttyUSB9"),
    ];
    for (name, stable) in stays {
        assert_eq!(devices.stable_name(&tree.dev(name)), tree.dev(stable));
    }
    let listed = devices.list();
    let by_path: Vec<_> = listed.iter().filter(|p| p.contains("by-path")).collect();
    let better = ["pci-2", "pci-3", "pci-4"].map(|n| tree.dev(&format!("serial/by-path/{n}")));
    assert_eq!(by_path, better.iter().collect::<Vec<_>>());
}

/// A connector on `tree`, as its file `config` says, and its owner's token.
fn start(tree: &Tree, config: Option<&str>) -> (RunningServer, tempfile::TempDir, Token) {
    let dir = tempfile::tempdir().unwrap();
    let token = Token::generate().unwrap();
    let text = config.map_or_else(|| config_file::to_text(&fake_config(20)), str::to_owned);
    std::fs::write(dir.path().join(config_file::CONFIG_FILE), text).unwrap();
    Clients::new(dir.path())
        .add(
            "Laptop",
            Role::Owner,
            &token.sha256_hex(),
            time::OffsetDateTime::now_utc(),
        )
        .unwrap();
    let server = RunningServer::start_service(&service(tree, dir.path())).unwrap();
    (server, dir, token)
}

fn service(tree: &Tree, dir: &Path) -> ServiceConfig {
    ServiceConfig {
        timing: ServerTiming {
            ports_dir: tree.path("dev"),
            sys_dir: tree.path("sys"),
            serial: Timing {
                retry: Duration::from_millis(50),
                poll_fast: Duration::from_millis(20),
                poll_slow: Duration::from_millis(50),
                ..Timing::default()
            },
            ..ServerTiming::default()
        },
        ..service_config(dir, Duration::from_mins(30))
    }
}

fn serial(port: String) -> ControllerConfig {
    ControllerConfig::GrblSerial {
        port,
        baud: 115_200,
        spindle: false,
        homing_timeout_s: 120,
    }
}

fn port_of(server: &RunningServer, i: usize) -> String {
    match &server.config().unwrap().machines[i].controller {
        ControllerConfig::GrblSerial { port, .. } => port.clone(),
        other => panic!("{other:?}"),
    }
}

/// Long on the simulator's fast clock.
fn job() -> String {
    format!(
        "G21\nG90\nM4 S0\n{}M5\n",
        "G1 X10 Y5 F600 S500\nG1 X20 Y5 F600 S500\n".repeat(2000)
    )
}

/// The first machine of a file of format 11 on `/dev/ttyUSB0`, with a job on it.
fn upgraded(tree: &Tree) -> (RunningServer, tempfile::TempDir, AllMachines, MachineId) {
    let text = format!(
        "format = 11\nname = \"Laser\"\n\n[controller]\nkind = \"grbl-serial\"\nport = \"{}\"\nbaud = 115200\n",
        tree.dev("ttyUSB0")
    );
    let (server, dir, token) = start(tree, Some(&text));
    let mut client = AllMachines::open(&server.addr().to_string(), &token);
    let id = client.ids()[0];
    client.wait_state(id, State::Idle);
    client.run(id, "a.gcode", &job());
    (server, dir, client, id)
}

fn plugged(tree: &Tree) -> VirtualPty {
    let link = tree.path("dev/ttyUSB0");
    let pty = VirtualPty::plug_with(&link, &[(32, "1")]);
    let node = std::fs::canonicalize(&link).unwrap();
    tree.adapter(&node, "1-1", Some("A1"), "usb-A1", "pci-1");
    pty
}

#[test]
fn same_device_is_refused_and_names_are_stable() {
    let tree = Tree::new();
    let _pty = plugged(&tree);
    let (server, dir, mut client, id) = upgraded(&tree);
    assert_eq!(port_of(&server, 0), tree.dev("ttyUSB0"), "as in its file");
    let add = |machine| Message::EditConfig {
        edits: vec![ConfigEdit::Add { machine }],
    };
    let by_id = tree.dev("serial/by-id/usb-A1");
    let answer = client.refused(None, &add(machine("Router", serial(by_id.clone()))));
    assert_eq!(code_of(&answer), ErrorCode::InvalidConfig);
    let text = "machines: Laser and Router use the same device";
    assert_eq!(text_of(&answer), text);
    let file = || std::fs::read_to_string(dir.path().join(config_file::CONFIG_FILE)).unwrap();
    assert!(file().starts_with("format = 11"), "nothing written");

    // The write that makes it format 12 gives A the name that stays, and its job goes on.
    let absent = machine("Router", serial(tree.dev("ttyUSB7")));
    let made = match client.ask_connector(&add(absent)) {
        Message::ConfigApplied { added, .. } => added[0].id,
        other => panic!("{other:?}"),
    };
    assert_eq!(port_of(&server, 0), by_id);
    assert_eq!(port_of(&server, 1), tree.dev("ttyUSB7"));
    assert!(file().starts_with("format = 12"));
    client.gets_on(id);

    // B's name leads to A's device later: B alone does without.
    symlink(tree.dev("ttyUSB0"), tree.path("dev/ttyUSB7")).unwrap();
    client.status(
        made,
        |s| matches!(s, Message::Status { detail: Some(d), .. } if d == "Used by Laser"),
    );
    client.gets_on(id);
    drop(client);
    server.close();
    drop(server);
    let error = RunningServer::start_service(&service(&tree, dir.path()))
        .err()
        .unwrap()
        .to_string();
    assert!(error.ends_with(text), "{error}");
}

#[test]
fn another_name_of_its_device_is_no_change_of_a_machine() {
    let tree = Tree::new();
    let _pty = plugged(&tree);
    let (server, _dir, mut client, id) = upgraded(&tree);
    let held: ConnectorConfig = server.config().unwrap();
    let from = MachineFields::of(&held.machines[0]);
    let mut to = from.clone();
    to.controller = serial(tree.dev("serial/by-path/pci-1"));
    let edits = vec![ConfigEdit::Set { id, from, to }];
    let answer = client.ask_connector(&Message::EditConfig { edits });
    assert!(
        matches!(answer, Message::ConfigApplied { .. }),
        "{answer:?}"
    );
    assert_eq!(port_of(&server, 0), tree.dev("serial/by-id/usb-A1"));
    client.gets_on(id);
}
