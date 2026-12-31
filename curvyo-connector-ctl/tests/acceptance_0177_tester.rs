//! `specs/0177` criteria 32, 33, 45 and 57, written from the specification: `curvyoctl` against a
//! connector with two fake machines. Nothing is timed.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fmt::Write as _;

use common::{Computer, Connector, computer, connector};

/// A connector with the machines `Laser` and `Router`, set up from `marc`.
fn rig() -> (Connector, Computer) {
    let connector = connector();
    let mut marc = computer("marc-laptop");
    let mut file = String::from("format = 12\nname = \"shop\"\nowner = \"Marc\"\n");
    for name in ["Laser", "Router"] {
        write!(
            file,
            "\n[[machines]]\nname = \"{name}\"\n\n[machines.controller]\nkind = \"fake\"\nlines_per_second = 20\n"
        )
        .unwrap();
    }
    std::fs::write(&marc.config, file).unwrap();
    marc.setup(&connector);
    (connector, marc)
}

#[test]
fn c32_c33_status_takes_one_machine_or_tells_all() {
    let (_connector, mut marc) = rig();
    let all = marc.ok(&["status"]);
    assert!(all.contains("Laser") && all.contains("Router"), "{all}");
    for name in ["router", "ROUTER"] {
        let one = marc.ok(&["status", "--machine", name]);
        assert!(one.contains("Router") && !one.contains("Laser"), "{one}");
    }
    for name in ["Lathe", "33333333-3333-4333-8333-333333333333"] {
        let ran = marc.run(&["status", "--machine", name]);
        assert_ne!(ran.code, 0, "{ran:?}");
        assert!(
            ran.err.contains("Laser") && ran.err.contains("Router"),
            "{ran:?}"
        );
    }
    for command in ["get-config", "reset"] {
        let ran = marc.run(&[command, "--machine", "Laser"]);
        assert_ne!(ran.code, 0, "{command}: {ran:?}");
        assert!(ran.err.contains("takes no --machine"), "{ran:?}");
    }
}

#[test]
fn c57_tools_apply_on_the_second_machine_leaves_the_first_unchanged() {
    let (_connector, mut marc) = rig();
    let before = marc.run(&["tools", "print", "--machine", "Laser"]);
    let file = marc.home.path().join("tools.json");
    let table = r#"{"format":1,"tools":[{"number":9,"name":"Saw","tool_id":"Saw"}]}"#;
    std::fs::write(&file, table).unwrap();
    let file = file.display().to_string();
    marc.ok(&["tools", "apply", &file, "--machine", "Router"]);
    let router = marc.ok(&["tools", "print", "--machine", "Router"]);
    assert!(router.contains("Saw"), "{router}");
    let after = marc.run(&["tools", "print", "--machine", "Laser"]);
    assert_eq!((after.code, &after.out), (before.code, &before.out));
}

/// Criterion 45: a Remove by the operation leaves the chains intact; a line changed by hand in the
/// log that stays is still reported.
#[test]
fn c45_after_a_remove_verify_is_clean_and_still_finds_a_changed_line() {
    let (connector, mut marc) = rig();
    for name in ["Laser", "Router"] {
        marc.run(&["fixed", "on", "--machine", name]);
        marc.run(&["fixed", "off", "--machine", name]);
    }
    let written = marc.ok(&["get-config"]);
    let laser_only = &written[..written.rfind("\n[[machines]]").unwrap()];
    let file = marc.config.display().to_string();
    std::fs::write(&marc.config, laser_only).unwrap();
    marc.ok(&["apply-config", "-f", &file]);
    let state = connector.dir.path().display().to_string();
    let verify = ["log", "verify", "--state-dir", state.as_str()];
    marc.ok(&verify);

    let admin = connector.dir.path().join("admin.log");
    let text = std::fs::read_to_string(&admin).unwrap();
    assert!(text.contains("machine-removed"), "{text}");
    // Not the last line: that one is only checked against the head an app holds
    // (`specs/yccg-cloud` criterion 81).
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let chained = lines.iter().position(|l| l.starts_with("#chain")).unwrap();
    lines[chained + 1].insert(0, 'x');
    assert!(lines.len() > chained + 2, "{text}");
    std::fs::write(&admin, lines.join("\n") + "\n").unwrap();
    let ran = marc.run(&verify);
    assert_eq!(ran.code, 1, "{ran:?}");
    assert!(
        format!("{}{}", ran.out, ran.err).contains("broken"),
        "{ran:?}"
    );
}
