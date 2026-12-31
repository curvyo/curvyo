//! `specs/3q0n` slice 6, S6-C10: one test per verb of `curvyoctl hook add` and `curvyoctl jog
//! arm|disarm|status`, run in process against a connector with an installed input hook (a script
//! that waits for the end of its stdin). No test waits on the wall clock.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use common::{Computer, Connector, computer};
use curvyo_connector_io::hooks::HookFolders;
use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};

/// A connector with the hook `jog-input` installed, set up from `marc`; the hooks folder lives as
/// long as the connector.
fn rig() -> (Connector, tempfile::TempDir, Computer) {
    let dir = tempfile::tempdir().unwrap();
    let hooks = tempfile::tempdir().unwrap();
    let script = hooks.path().join("jog-input");
    std::fs::write(&script, "#!/bin/sh\ncat > /dev/null\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let service = ServiceConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: dir.path().to_owned(),
        host_name: "workshop-pi".into(),
        timing: ServerTiming::default(),
        hooks: Some((
            HookFolders::only(hooks.path(), dir.path()).unwrap(),
            Duration::from_secs(5),
        )),
    };
    let connector = Connector {
        server: RunningServer::start_service(&service).unwrap(),
        dir,
    };
    let mut marc = computer("marc-laptop");
    marc.setup(&connector);
    (connector, hooks, marc)
}

/// S6-C1, S6-C10: `hook add` enables the installed hook by name, the connector holds its client
/// and the configuration lists it (under its machine); a second hook, an unknown hook and a bad number
/// are refused; `hook remove` takes it away again.
#[test]
fn s6_c10_hook_add_and_remove() {
    let (_connector, _hooks, mut marc) = rig();
    assert_eq!(
        marc.ok(&["hook", "add", "jog-input", "--arg", "2"]),
        "Enabled jog-input as hook-jog-input; it moves nothing until: curvyoctl jog arm\n"
    );
    let config = marc.ok(&["get-config"]);
    assert!(config.contains("format = 12"), "{config}");
    assert!(
        config.contains("[[machines.inputs]]") && config.contains("id = \"jog-input\""),
        "{config}"
    );
    // The hook program connects on its own after it is started: wait for it, with a deadline.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !marc.ok(&["clients"]).contains("hook-jog-input") {
        assert!(
            std::time::Instant::now() < deadline,
            "the hook never connected"
        );
        std::thread::yield_now();
    }
    let second = marc.run(&["hook", "add", "jog-input", "--id", "other"]);
    assert_eq!(second.code, 1);
    assert!(
        second.err.contains("has an input hook already"),
        "{}",
        second.err
    );
    assert_eq!(
        marc.run(&["hook", "add", "jog-input", "--arg", "x"]).code,
        2
    );
    assert_eq!(
        marc.ok(&["hook", "remove", "jog-input"]),
        "Removed hook-jog-input\n"
    );
    let gone = marc.run(&["hook", "remove", "jog-input"]);
    assert_eq!(gone.code, 1);
    assert!(!marc.ok(&["clients"]).contains("hook-jog-input"));
    let unknown = marc.run(&["hook", "add", "not-installed"]);
    assert_eq!(unknown.code, 1);
    assert!(unknown.err.contains("not installed"), "{}", unknown.err);
}

/// S6-C7, S6-C10: `jog arm` from this computer (the connector's own address) arms and says for how
/// long.
#[test]
fn s6_c10_jog_arm() {
    let (_connector, _hooks, mut marc) = rig();
    let out = marc.ok(&["jog", "arm"]);
    assert!(
        out.starts_with("Jog device armed by curvyoctl@marc-laptop, disarms in 10:00"),
        "{out}"
    );
    assert_eq!(marc.run(&["jog"]).code, 2);
    assert_eq!(marc.run(&["jog", "go"]).code, 2);
}

/// S6-C7, S6-C10: `jog disarm` disarms; disarming what is not armed is no error.
#[test]
fn s6_c10_jog_disarm() {
    let (_connector, _hooks, mut marc) = rig();
    marc.ok(&["jog", "arm"]);
    assert_eq!(marc.ok(&["jog", "disarm"]), "Jog device not armed\n");
    assert_eq!(marc.ok(&["jog", "disarm"]), "Jog device not armed\n");
}

/// S6-C7, S6-C10: `jog status` says armed or not.
#[test]
fn s6_c10_jog_status() {
    let (_connector, _hooks, mut marc) = rig();
    assert_eq!(marc.ok(&["jog", "status"]), "Jog device not armed\n");
    marc.ok(&["jog", "arm"]);
    let out = marc.ok(&["jog", "status"]);
    assert!(
        out.starts_with("Jog device armed by curvyoctl@marc-laptop, disarms in "),
        "{out}"
    );
}
