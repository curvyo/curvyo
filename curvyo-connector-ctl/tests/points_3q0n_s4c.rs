//! `specs/3q0n` slice 4c, S4c-C14: `curvyoctl points list|set|active|go|clear` run in process
//! against a connector whose controller is the virtual GRBL behind a recording TCP listener.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::virtual_tcp::VirtualTcp;
use common::{
    Computer, app_login, app_pairs, code_of, computer, connector, grbl_config, wait_idle,
};

fn rig() -> (VirtualTcp, common::Connector, Computer) {
    let machine = VirtualTcp::start();
    let connector = connector();
    let mut marc = computer("marc-laptop");
    std::fs::write(&marc.config, grbl_config(&machine)).unwrap();
    marc.setup(&connector);
    let code = code_of(&marc.ok(&["pair", "--name", "Watcher", "--owner"]));
    let mut app = app_login(&connector, &app_pairs(&connector, &code));
    wait_idle(&mut app);
    (machine, connector, marc)
}

fn lines_with(machine: &VirtualTcp, word: &str) -> Vec<String> {
    // The status requests (`?`) are real-time bytes between the lines.
    machine
        .sent()
        .replace('?', "")
        .lines()
        .filter(|l| l.contains(word))
        .map(str::to_owned)
        .collect()
}

#[test]
fn s4c_c14_list_prints_every_row_with_the_active_mark() {
    let (_machine, _connector, mut marc) = rig();
    let out = marc.ok(&["points", "list"]);
    let rows: Vec<&str> = out.lines().collect();
    assert_eq!(rows.len(), 9, "{out}");
    assert!(
        rows[0].starts_with("G54  Work zero 1  X 0.000 Y 0.000 Z 0.000  active"),
        "{out}"
    );
    assert!(rows[7].starts_with("G28  Park position"), "{out}");
    assert!(rows[8].starts_with("G30  Second position"), "{out}");
}

#[test]
fn s4c_c14_set_here_and_typed_send_the_panels_bytes() {
    let (machine, _connector, mut marc) = rig();
    assert!(
        marc.ok(&["points", "set", "G28", "--here"])
            .contains("G28: written")
    );
    assert_eq!(lines_with(&machine, "G28.1"), ["G28.1"]);
    marc.ok(&["points", "set", "G55", "--here", "--axes", "X,Y"]);
    marc.ok(&["points", "set", "G56", "--x", "12.5", "--z", "-3"]);
    marc.ok(&["points", "set", "G92", "--here", "--axes", "Z"]);
    assert_eq!(
        lines_with(&machine, "G10 L20"),
        ["G10 L20 P2 X0 Y0", "G10 L20 P3 X12.5 Z-3"]
    );
    assert_eq!(lines_with(&machine, "G92 "), ["G92 Z0"]);
    // Typed coordinates are for work zeros only; G28 and G30 take only --here.
    for args in [
        &["points", "set", "G28", "--x", "1"][..],
        &["points", "set", "G30", "--axes", "X"],
        &["points", "set", "G92", "--x", "1"],
        &["points", "set", "G54"],
        &["points", "set", "G54", "--here", "--x", "1"],
        &["points", "set", "G99", "--here"],
        &["points", "active", "G28"],
        &["points", "clear", "G54"],
        &["points", "frob"],
        &["points"],
    ] {
        assert_eq!(marc.run(args).code, 2, "{args:?}");
    }
}

#[test]
fn s4c_c14_active_and_clear_send_their_words_and_the_list_shows_them() {
    let (machine, _connector, mut marc) = rig();
    assert!(
        marc.ok(&["points", "active", "G57"])
            .contains("G57: written")
    );
    assert_eq!(lines_with(&machine, "G57"), ["G57"]);
    let out = marc.ok(&["points", "list"]);
    assert!(
        out.lines()
            .any(|l| l.starts_with("G57") && l.ends_with("active")),
        "{out}"
    );
    assert!(
        marc.ok(&["points", "clear", "G92"])
            .contains("G92: written")
    );
    assert_eq!(lines_with(&machine, "G92.1"), ["G92.1"]);
}

#[test]
fn s4c_c14_go_needs_raise_on_a_mill_and_sends_the_legs_as_jog_lines() {
    let (machine, _connector, mut marc) = rig();
    marc.ok(&["points", "set", "G28", "--here"]);
    // `$32=0`: a mill. No Change height, no motion.
    let ran = marc.run(&["points", "go", "G28"]);
    assert_eq!(ran.code, 2, "{ran:?}");
    assert!(ran.err.contains("--raise"), "{ran:?}");
    assert_eq!(lines_with(&machine, "$J=G90 G53"), Vec::<String>::new());
    let out = marc.ok(&["points", "go", "G28", "--raise", "10"]);
    assert!(out.contains("G28: went there"), "{out}");
    // The head stands at G28 already: Z is above the raise height or the raise leg is sent; the
    // XY leg is always one line, and nothing is a G28 or G30 move.
    let jog = lines_with(&machine, "$J=G90 G53");
    assert!(jog.last().unwrap().contains("X0.000 Y0.000"), "{jog:?}");
    assert!(
        machine
            .sent()
            .replace('?', "")
            .lines()
            .all(|l| l != "G28" && l != "G30")
    );
    // Lower Z: one Z line to the row's Z.
    let before = lines_with(&machine, "$J=G90 G53").len();
    let out = marc.ok(&["points", "go", "G28", "--lower"]);
    assert!(out.contains("G28: lowered"), "{out}");
    let jog = lines_with(&machine, "$J=G90 G53");
    assert_eq!(jog.len(), before + 1);
    assert!(jog.last().unwrap().contains(" Z0.000 "), "{jog:?}");
}

#[test]
fn s4c_c14_in_laser_mode_go_is_one_xy_line_without_raise() {
    let (machine, _connector, mut marc) = rig();
    marc.ok(&["settings", "set", "$32=1"]);
    marc.ok(&["points", "set", "G30", "--here"]);
    let before = lines_with(&machine, "$J=G90 G53").len();
    marc.ok(&["points", "go", "G30"]);
    let jog = lines_with(&machine, "$J=G90 G53");
    assert_eq!(jog.len(), before + 1, "{jog:?}");
    assert!(!jog.last().unwrap().contains('Z'), "{jog:?}");
}

#[test]
fn s4c_c06_a_point_lock_keeps_curvyoctl_and_the_app_from_writing_it_and_all_never_locks_it() {
    let (machine, _connector, mut marc) = rig();
    marc.ok(&["settings", "get"]);
    let out = marc.ok(&["settings", "lock", "G55", "active-system"]);
    assert!(
        out.contains("G55") && out.contains("active-system"),
        "{out}"
    );
    let before = machine.sent().replace('?', "").len();
    let ran = marc.run(&["points", "set", "G55", "--here"]);
    assert_eq!(ran.code, 1);
    assert!(
        ran.out.contains("G55: not sent, locked at the connector"),
        "{ran:?}"
    );
    let ran = marc.run(&["points", "active", "G56"]);
    assert_eq!(ran.code, 1);
    assert_eq!(
        machine.sent().replace('?', "").len() - before,
        0,
        "no byte for a locked row"
    );
    // Go to is not a write: it still works on the locked row.
    marc.ok(&["points", "go", "G55", "--raise", "5"]);
    // `lock --all` keeps its meaning: the `$` keys only, so Zero is never blocked.
    marc.ok(&["settings", "lock", "--all"]);
    let locks = marc.ok(&["settings", "locks"]);
    assert!(
        locks.lines().filter(|l| l.starts_with("G5")).count() == 1,
        "{locks}"
    );
    assert!(
        locks.lines().filter(|l| l.starts_with("G56")).count() == 0,
        "{locks}"
    );
}
