//! `specs/0177` where two things of the connector meet: a removal and an answer still owed, a
//! start and an addition, a start and another holder of the state folder.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::time::Duration;

use common::raw_client::AllMachines;
use common::service::{fake_config, service_config};
use common::shop::{Shop, idle, sim, try_start, until};
use curvyo_connector_core::addon::AddonConfig;
use curvyo_connector_core::{ConfigEdit, ConnectorMachine, InputConfig, Message};
use curvyo_connector_io::hooks::HookFolders;
use curvyo_connector_io::server::{RunningServer, ServerError, ServiceConfig};
use curvyo_connector_io::state_dir;

/// MM10: who waits for the settings of a machine is told when it goes.
#[test]
fn a_settings_read_that_waits_is_answered_when_its_machine_is_removed() {
    let (a, b) = (sim(), sim());
    let shop = Shop::two(&a, &b);
    let (mut client, _, id) = idle(&shop);
    b.go_silent();
    client.send(Some(id), &Message::ReadSettings);
    // Answered in turn, so the read waits by now.
    client.ask_connector(&Message::GetConfig);
    let mut other = shop.open(&shop.owner);
    let edits = vec![ConfigEdit::Remove { id }];
    let removed = other.ask_connector(&Message::EditConfig { edits });
    assert!(
        matches!(removed, Message::ConfigApplied { .. }),
        "{removed:?}"
    );
    client.next(|from, m| from == Some(id) && matches!(m, Message::Error { .. }));
}

fn program(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// ADR gy9m R6: the start calls `end stopped` after the connector listens. A machine that comes
/// during that call has its hooks, its input hook once.
#[test]
fn a_machine_added_while_the_start_ends_the_add_ons_gets_its_hooks_once() {
    let shop = Shop::new(vec![fake_config(20).machines.remove(0)]);
    let Shop {
        server, dir, owner, ..
    } = shop;
    server.close();
    let port = server.addr().port();
    drop(server);

    let hooks = tempfile::tempdir().unwrap();
    let at = hooks.path().display().to_string();
    let gate = format!(
        "#!/bin/sh\ntouch {at}/called\nwhile [ -d {at} ] && [ ! -e {at}/go ]; do sleep 0.02; done\n"
    );
    program(hooks.path(), "gate", &gate);
    program(
        hooks.path(),
        "dial",
        &format!("#!/bin/sh\necho one >> {at}/dials\ncat > /dev/null\n"),
    );
    let mut config = curvyo_connector_io::config_file::load(dir.path())
        .unwrap()
        .unwrap();
    config.machines[0].addons = vec![AddonConfig {
        id: "air".into(),
        kind: "air-pump".into(),
        flow: true,
        hook: "gate".into(),
        args: Vec::new(),
    }];
    curvyo_connector_io::config_file::store(dir.path(), &config).unwrap();
    let folders = HookFolders::only(hooks.path(), dir.path()).unwrap();
    let service = ServiceConfig {
        listen: ([127, 0, 0, 1], port).into(),
        hooks: Some((folders, Duration::from_mins(1))),
        ..service_config(dir.path(), Duration::from_mins(30))
    };
    let start = std::thread::spawn(move || RunningServer::start_service(&service).unwrap());
    until("the start ends the add-ons", || {
        hooks.path().join("called").exists()
    });
    let mut client = AllMachines::open(&format!("127.0.0.1:{port}"), &owner);
    let router = ConnectorMachine {
        name: "Router".into(),
        inputs: vec![InputConfig {
            id: "dial".into(),
            hook: "dial".into(),
            args: Vec::new(),
        }],
        ..fake_config(20).machines.remove(0)
    };
    let edits = vec![ConfigEdit::Add { machine: router }];
    let answer = client.ask_connector(&Message::EditConfig { edits });
    assert!(
        matches!(answer, Message::ConfigApplied { .. }),
        "{answer:?}"
    );
    let dials = || std::fs::read_to_string(hooks.path().join("dials")).unwrap_or_default();
    until("the new machine's input hook runs", || !dials().is_empty());
    std::fs::write(hooks.path().join("go"), "").unwrap();
    let server = start.join().unwrap();
    // Its threads end with it, so a second hook would have run by then.
    server.close();
    assert_eq!(dials(), "one\n");
}

/// MM17: the file is read under the lock, so an app that holds it is waited out, not overtaken.
#[test]
fn a_start_takes_the_lock_before_it_reads_the_configuration() {
    let (dir, hooks) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let _held = state_dir::lock(dir.path()).unwrap();
    std::fs::write(dir.path().join("connector.toml"), "name = [").unwrap();
    let refused = try_start(dir.path(), hooks.path()).err().unwrap();
    assert!(matches!(refused, ServerError::StateDir(_)), "{refused:?}");
}
