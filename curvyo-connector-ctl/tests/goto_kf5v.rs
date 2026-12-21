//! `specs/kf5v` criteria 2, 4, 5, 7, 10, 11, 15: `curvyoctl goto --x --y --z` run in process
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

fn sent(machine: &VirtualTcp) -> Vec<String> {
    // The status requests (`?`) are real-time bytes between the lines.
    machine
        .sent()
        .replace('?', "")
        .lines()
        .map(str::to_owned)
        .collect()
}

fn jogs(machine: &VirtualTcp) -> Vec<String> {
    sent(machine)
        .into_iter()
        .filter(|l| l.starts_with("$J=G90 G53"))
        .collect()
}

#[test]
fn kf5v_c15_xy_only_is_one_jog_line_in_machine_coordinates_without_z() {
    let (machine, _connector, mut marc) = rig();
    let out = marc.ok(&["goto", "--x", "12.5", "--y", "3"]);
    assert_eq!(out.trim(), "");
    let jog = jogs(&machine);
    assert_eq!(jog.len(), 1, "{jog:?}");
    assert!(jog[0].contains("X12.500 Y3.000"), "{jog:?}");
    assert!(!jog[0].contains('Z'), "{jog:?}");
}

#[test]
fn kf5v_c4_z_goes_first_when_it_rises_and_last_when_it_sinks() {
    let (machine, _connector, mut marc) = rig();
    marc.ok(&["goto", "--z", "-3"]);
    assert_eq!(jogs(&machine).len(), 1);
    marc.ok(&["goto", "--x", "10", "--z", "5"]);
    let jog = jogs(&machine);
    assert_eq!(jog.len(), 3, "{jog:?}");
    assert!(
        jog[1].contains(" Z5.000 ") && !jog[1].contains('X'),
        "{jog:?}"
    );
    assert!(
        jog[2].contains("X10.000") && !jog[2].contains('Z'),
        "{jog:?}"
    );
    marc.ok(&["goto", "--x", "20", "--z", "-4"]);
    let jog = jogs(&machine);
    assert_eq!(jog.len(), 5, "{jog:?}");
    assert!(
        jog[3].contains("X20.000") && !jog[3].contains('Z'),
        "{jog:?}"
    );
    assert!(
        jog[4].contains(" Z-4.000 ") && !jog[4].contains('X'),
        "{jog:?}"
    );
}

#[test]
fn kf5v_c7_no_line_switches_the_spindle_on() {
    let (machine, _connector, mut marc) = rig();
    marc.ok(&["goto", "--x", "10", "--z", "-2"]);
    let all = sent(&machine);
    assert!(
        all.iter()
            .all(|l| !l.contains("M3") && !l.contains("M4") && !l.contains(" S")),
        "{all:?}"
    );
}

#[test]
fn kf5v_c2_a_target_where_the_head_stands_sends_nothing() {
    let (machine, _connector, mut marc) = rig();
    let out = marc.ok(&["goto", "--x", "0", "--y", "0"]);
    assert_eq!(out.trim(), "");
    assert_eq!(jogs(&machine), Vec::<String>::new());
}

#[test]
fn kf5v_c11_a_missing_axis_or_a_word_for_a_number_is_a_usage_error_and_sends_nothing() {
    let (machine, _connector, mut marc) = rig();
    for args in [
        &["goto"][..],
        &["goto", "--x", "abc"],
        &["goto", "--y", "nan"],
        &["goto", "--z", "1", "extra"],
    ] {
        assert_eq!(marc.run(args).code, 2, "{args:?}");
    }
    assert_eq!(jogs(&machine), Vec::<String>::new());
}

#[test]
fn kf5v_c10_with_homing_on_and_the_machine_not_homed_it_says_home_first() {
    let (machine, _connector, mut marc) = rig();
    marc.ok(&["settings", "set", "$22=1"]);
    let ran = marc.run(&["goto", "--x", "10"]);
    assert_eq!(ran.code, 1, "{ran:?}");
    assert!(ran.err.contains("Home first."), "{ran:?}");
    assert_eq!(jogs(&machine), Vec::<String>::new());
}
