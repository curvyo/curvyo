//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 2 (Locks) written by the tester
//! from the criteria alone (S2-C4, S2-C5, S2-C7, S2-C12 and the `curvyoctl` side of S2-C1): the
//! command line against a configured connector driving the virtual GRBL, whose every received
//! byte is kept.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Instant;

mod common;

use common::virtual_tcp::VirtualTcp;
use common::{Computer, Connector, WAIT, computer, connector, grbl_config};
use curvyo_connector_core::virtual_grbl::GrblSettings;

struct Rig {
    machine: VirtualTcp,
    marc: Computer,
    connector: Connector,
}

fn rig() -> Rig {
    let machine = VirtualTcp::start();
    let connector = connector();
    let mut marc = computer("marc-laptop");
    std::fs::write(&marc.config, grbl_config(&machine)).unwrap();
    marc.setup(&connector);
    let until = Instant::now() + WAIT;
    loop {
        if marc.run(&["settings", "get"]).code == 0 {
            break;
        }
        assert!(Instant::now() < until, "the connector never read settings");
        std::thread::yield_now();
    }
    Rig {
        machine,
        marc,
        connector,
    }
}

fn log(rig: &Rig) -> String {
    std::fs::read_to_string(rig.connector.dir.path().join("admin.log")).unwrap_or_default()
}

/// S2-C4: `lock` names who and when in `locks`, "n of m locked", and `admin.log` has the calls.
#[test]
fn s2_c4_lock_then_locks_prints_who_when_and_the_count() {
    let mut rig = rig();
    let total = GrblSettings::default().listing().len();
    let out = rig.marc.ok(&["settings", "lock", "110", "$111"]);
    assert!(out.contains("$110") && out.contains("$111"), "{out}");
    assert!(out.contains(&format!("2 of {total} locked")), "{out}");
    let out = rig.marc.ok(&["settings", "locks"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    for (line, key) in lines.iter().zip(["$110", "$111"]) {
        assert!(line.starts_with(key), "{line}");
        // Who set it (a client name) and when (a UTC stamp).
        assert!(line.contains('@'), "who: {line}");
        assert!(
            line.split_whitespace()
                .any(|w| w.len() == 20 && w.ends_with('Z') && w.contains('T')),
            "when: {line}"
        );
    }
    assert_eq!(lines[2], format!("2 of {total} locked"));
    let log = log(&rig);
    for key in ["$110", "$111"] {
        assert!(
            log.lines()
                .any(|l| l.contains(key) && l.to_lowercase().contains("lock")),
            "{log}"
        );
    }
    // No locks: the list says so.
    rig.marc.ok(&["settings", "unlock", "--all"]);
    let out = rig.marc.ok(&["settings", "locks"]);
    assert!(out.contains(&format!("0 of {total} locked")), "{out}");
}

/// S2-C5 + S2-C12: `lock --all`, then `set` and `import` send zero bytes; a row the table never had
/// is not locked ("n of m").
#[test]
fn s2_c5_c12_lock_all_then_set_and_import_send_nothing() {
    let mut rig = rig();
    let total = GrblSettings::default().listing().len();
    let out = rig.marc.ok(&["settings", "lock", "--all"]);
    assert!(out.contains(&format!("{total} of {total} locked")), "{out}");
    let ran = rig.marc.run(&["settings", "set", "110=700", "111=800"]);
    assert!(ran.out.contains("locked"), "{ran:?}");
    assert_eq!(ran.out.lines().count(), 2, "{ran:?}");
    let path = rig
        .marc
        .home
        .path()
        .join("in.settings")
        .display()
        .to_string();
    std::fs::write(&path, "$110=700\n$111=800\n$120=77\n").unwrap();
    let ran = rig.marc.run(&["settings", "import", "-f", &path]);
    assert!(ran.out.contains("locked"), "{ran:?}");
    assert!(
        rig.machine.writes().is_empty(),
        "{:?}",
        rig.machine.writes()
    );
}

/// S2-C12: a `set` mixing a locked and unlocked row writes only the unlocked one, in order; so
/// does an `import`.
#[test]
fn s2_c12_set_and_import_with_a_mix_write_the_unlocked_rows_only() {
    let mut rig = rig();
    rig.marc.ok(&["settings", "lock", "111"]);
    let ran = rig
        .marc
        .run(&["settings", "set", "110=700", "111=800", "112=600"]);
    let lines: Vec<&str> = ran.out.lines().collect();
    assert_eq!(lines.len(), 3, "{ran:?}");
    assert!(lines[0].contains("written"), "{}", lines[0]);
    assert!(
        lines[1].contains("locked") && lines[1].starts_with("$111"),
        "{}",
        lines[1]
    );
    assert!(lines[2].contains("written"), "{}", lines[2]);
    assert_eq!(rig.machine.writes(), ["$110=700", "$112=600"]);
    let path = rig
        .marc
        .home
        .path()
        .join("in.settings")
        .display()
        .to_string();
    std::fs::write(&path, "$111=900\n$120=55\n").unwrap();
    let ran = rig.marc.run(&["settings", "import", "-f", &path]);
    assert!(ran.out.contains("locked"), "{ran:?}");
    assert_eq!(rig.machine.writes(), ["$110=700", "$112=600", "$120=55"]);
    // The current value of the locked row never changed.
    let now = rig.marc.ok(&["settings", "get", "111"]);
    assert!(now.starts_with("$111=500"), "{now}");
}

/// S2-C7: `unlock` from this computer (loopback) lifts and logs, and the key writes again; `unlock
/// --all` lifts the rest.
#[test]
fn s2_c7_unlock_from_the_host_lifts_and_is_logged() {
    let mut rig = rig();
    rig.marc.ok(&["settings", "lock", "110", "111"]);
    let out = rig.marc.ok(&["settings", "unlock", "110"]);
    assert!(out.contains("$111") && !out.contains("$110  "), "{out}");
    let ran = rig.marc.run(&["settings", "set", "110=700", "111=800"]);
    assert!(
        ran.out.lines().next().unwrap().contains("written"),
        "{ran:?}"
    );
    assert_eq!(rig.machine.writes(), ["$110=700"]);
    let log = log(&rig);
    assert!(
        log.lines()
            .any(|l| l.contains("$110") && l.to_lowercase().contains("unlock")),
        "{log}"
    );
    rig.marc.ok(&["settings", "unlock", "--all"]);
    rig.marc.ok(&["settings", "set", "111=800"]);
    assert_eq!(rig.machine.writes(), ["$110=700", "$111=800"]);
}

/// Usage: `lock` and `unlock` need keys or `--all`, not both and not neither; a word that is no
/// key is a usage error; nothing reaches the machine.
#[test]
fn s2_lock_usage_errors_are_exit_2() {
    let mut rig = rig();
    for line in [
        vec!["settings", "lock"],
        vec!["settings", "unlock"],
        vec!["settings", "lock", "--all", "110"],
        vec!["settings", "lock", "abc"],
        vec!["settings", "locks", "110"],
    ] {
        let ran = rig.marc.run(&line);
        assert_eq!(ran.code, 2, "{line:?}: {ran:?}");
    }
    assert!(rig.machine.writes().is_empty(), "lock check");
}
