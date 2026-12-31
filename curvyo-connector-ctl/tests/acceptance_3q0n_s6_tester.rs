//! Acceptance tests of `specs/3q0n` slice 6 (S6-C1, S6-C7, S6-C10) at `curvyoctl`, written by the
//! tester from the criteria and ADR 2sak: `hook add|remove`, `jog arm|disarm|status` against a
//! configured connector with a hooks folder, and what a member gets. No test sleeps.
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use curvyo_connector_core::{ClientKind, ErrorCode, Message};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, open_paired_as};
use curvyo_connector_io::hooks::{HOOK_TIMEOUT, HookFolders};
use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};

mod common;

use common::{Computer, Connector, WAIT, app_pairs, code_of, computer};

struct Rig {
    connector: Connector,
    marc: Computer,
    _hooks: tempfile::TempDir,
}

fn rig() -> Rig {
    let hooks = tempfile::tempdir().unwrap();
    let script = hooks.path().join("jog-input");
    std::fs::write(&script, "#!/bin/sh\ncat >/dev/null\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let service = ServiceConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: dir.path().to_owned(),
        host_name: "workshop-pi".into(),
        timing: ServerTiming::default(),
        hooks: Some((
            HookFolders::only(hooks.path(), dir.path()).unwrap(),
            HOOK_TIMEOUT,
        )),
    };
    let connector = Connector {
        server: RunningServer::start_service(&service).unwrap(),
        dir,
    };
    let mut marc = computer("marc-laptop");
    marc.setup(&connector);
    Rig {
        connector,
        marc,
        _hooks: hooks,
    }
}

fn admin_log(rig: &Rig) -> String {
    std::fs::read_to_string(rig.connector.dir.path().join("admin.log")).unwrap_or_default()
}

/// S6-C10, S6-C1: `hook add` enables the installed hook by name (under its machine), a second is refused,
/// one that is not installed is refused, `hook remove` takes it away.
#[test]
fn s6_c10_hook_add_and_remove() {
    let mut rig = rig();
    let out = rig.marc.ok(&["hook", "add", "jog-input", "--arg", "2"]);
    assert!(out.contains("jog-input"), "{out}");
    let config = rig.marc.ok(&["get-config"]);
    assert!(config.contains("format = 12"), "{config}");
    assert!(config.contains("[[machines.inputs]]"), "{config}");
    assert!(config.contains("hook = \"jog-input\""), "{config}");
    assert!(
        config.contains("args = [2]") || config.contains("args = [\n"),
        "{config}"
    );
    let log = admin_log(&rig);
    assert!(log.contains("input-hook-added"), "{log}");
    // At most one per machine.
    let ran = rig
        .marc
        .run(&["hook", "add", "jog-input", "--id", "second"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    // Not installed, a path, a bad number.
    for line in [
        vec!["hook", "add", "nosuch"],
        vec!["hook", "add", "../jog-input"],
        vec!["hook", "add", "/bin/sh"],
        vec!["hook", "add", "jog-input", "--arg", "1000001"],
        vec!["hook", "add", "jog-input", "--arg", "-1"],
        vec!["hook", "add", "jog-input", "--arg", "x"],
        vec!["hook", "add"],
        vec!["hook", "add", "a", "b"],
        vec!["hook"],
        vec!["hook", "fly"],
    ] {
        let ran = rig.marc.run(&line);
        assert_ne!(ran.code, 0, "{line:?}: {ran:?}");
    }
    assert!(rig.marc.ok(&["get-config"]).contains("[[machines.inputs]]"));
    // Remove the unknown, then the real one.
    assert_ne!(rig.marc.run(&["hook", "remove", "nothere"]).code, 0);
    let out = rig.marc.ok(&["hook", "remove", "jog-input"]);
    assert!(out.contains("jog-input"), "{out}");
    assert!(!rig.marc.ok(&["get-config"]).contains("[[machines.inputs]]"));
    // After a remove a new one can be added again.
    rig.marc.ok(&["hook", "add", "jog-input", "--id", "dial"]);
    assert!(rig.marc.ok(&["get-config"]).contains("id = \"dial\""));
}

/// S6-C7, S6-C10: arm, status and disarm from `curvyoctl` on the connector's own computer, each a
/// log line with client and time.
#[test]
fn s6_c07_c10_jog_arm_status_disarm_and_the_audit() {
    let mut rig = rig();
    assert_eq!(rig.marc.ok(&["jog", "status"]), "Jog device not armed\n");
    let out = rig.marc.ok(&["jog", "arm"]);
    assert!(
        out.starts_with("Jog device armed by curvyoctl@marc-laptop"),
        "{out}"
    );
    assert!(out.contains("9:5") || out.contains("10:00"), "{out}");
    let out = rig.marc.ok(&["jog", "status"]);
    assert!(out.contains("armed by curvyoctl@marc-laptop"), "{out}");
    assert_eq!(rig.marc.ok(&["jog", "disarm"]), "Jog device not armed\n");
    assert_eq!(rig.marc.ok(&["jog", "status"]), "Jog device not armed\n");
    // Disarm when not armed is quiet and fine.
    assert_eq!(rig.marc.ok(&["jog", "disarm"]), "Jog device not armed\n");
    let log = admin_log(&rig);
    for event in ["jog-armed", "jog-disarmed", "jog-arm-status"] {
        let line = log
            .lines()
            .find(|l| l.contains(event))
            .unwrap_or_else(|| panic!("{event} in {log}"));
        assert!(line.contains("curvyoctl@marc-laptop"), "{line}");
        assert!(
            line.contains('T') && line.contains('Z'),
            "a UTC time in {line}"
        );
    }
    // Usage errors.
    for line in [vec!["jog"], vec!["jog", "fly"], vec!["jog", "arm", "now"]] {
        assert_eq!(rig.marc.run(&line).code, 2, "{line:?}");
    }
}

/// S6-C7: a member gets `OwnerRequired` for every arm call, whatever it greets as.
#[test]
fn s6_c07_a_member_gets_owner_required_for_arm_disarm_and_status() {
    let mut rig = rig();
    let out = rig.marc.ok(&["pair", "--name", "Phone"]);
    let code = code_of(&out);
    let token = app_pairs(&rig.connector, &code);
    for kind in [ClientKind::Ctl, ClientKind::App] {
        let mut member = open_paired_as(
            kind,
            &rig.connector.address(),
            rig.connector.server.spki(),
            &token,
            CONNECT_TIMEOUT,
        )
        .unwrap()
        .0;
        for message in [Message::ArmJog, Message::DisarmJog, Message::GetJogArm] {
            let answer = member.request(&message, Instant::now() + WAIT).unwrap();
            assert!(
                matches!(
                    answer,
                    Message::Error {
                        code: ErrorCode::OwnerRequired,
                        ..
                    }
                ),
                "{kind:?} {message:?}: {answer:?}"
            );
        }
    }
    // Nothing changed.
    assert_eq!(rig.marc.ok(&["jog", "status"]), "Jog device not armed\n");
    let _ = Duration::ZERO;
}
