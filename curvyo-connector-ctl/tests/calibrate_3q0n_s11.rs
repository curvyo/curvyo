//! `specs/3q0n` S11-C11: `curvyoctl settings calibrate` run in process against a connector whose
//! controller is the virtual GRBL behind a TCP listener that records every byte.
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
    let code = code_of(&marc.ok(&["pair", "--name", "Watcher"]));
    let mut watcher = app_login(&connector, &app_pairs(&connector, &code));
    wait_idle(&mut watcher);
    (machine, connector, marc)
}

fn golden(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

/// S11-C11: without `--write` it prints key, old, new and percent (golden) and sends nothing.
#[test]
fn s11_c11_calibrate_prints_the_proposal_and_sends_nothing() {
    let (machine, _connector, mut marc) = rig();
    let out = marc.ok(&[
        "settings",
        "calibrate",
        "X",
        "--commanded",
        "100",
        "--measured",
        "98.6",
    ]);
    assert_eq!(out, golden("settings_calibrate.txt"));
    assert_eq!(
        machine.writes(),
        Vec::<String>::new(),
        "{:?}",
        machine.sent()
    );
    // The same numbers within the typed accuracy: no proposal.
    let within = marc.ok(&[
        "settings",
        "calibrate",
        "Y",
        "--commanded",
        "100",
        "--measured",
        "100.02",
    ]);
    assert_eq!(within, "Within tolerance, no change proposed\n");
}

/// S11-C11: with `--write` it sends the proposal as `WriteSettings` with `base`: one `$100=` line
/// with the value it printed, and a stale value would not go (the panel's rule).
#[test]
fn s11_c11_calibrate_with_write_sends_the_same_write_as_the_panel() {
    let (machine, _connector, mut marc) = rig();
    let out = marc.ok(&[
        "settings",
        "calibrate",
        "X",
        "--commanded",
        "100",
        "--measured",
        "98.6",
        "--write",
    ]);
    assert_eq!(
        out,
        format!("{}$100: written\n", golden("settings_calibrate.txt"))
    );
    assert_eq!(machine.writes(), ["$100=253.550"]);
}

/// A correction above 5 % is not written without the second, agreeing measurement; the usage
/// errors are exit 2.
#[test]
fn s11_c11_a_large_correction_needs_a_second_measurement_and_usage_errors_exit_2() {
    let (machine, _connector, mut marc) = rig();
    let args = [
        "settings",
        "calibrate",
        "Z",
        "--commanded",
        "10",
        "--measured",
        "9",
    ];
    let ran = marc.run(&[args.as_slice(), &["--write"]].concat());
    assert_eq!(ran.code, 1, "{ran:?}");
    assert!(ran.out.contains("measure a second time"), "{}", ran.out);
    assert_eq!(machine.writes(), Vec::<String>::new());
    let off = marc.run(&[args.as_slice(), &["--again", "9.4", "--write"]].concat());
    assert_eq!(off.code, 1, "{off:?}");
    assert_eq!(machine.writes(), Vec::<String>::new());
    let ok = marc.ok(&[args.as_slice(), &["--again", "9.02", "--write"]].concat());
    assert!(ok.contains("$102: written"), "{ok}");
    assert_eq!(machine.writes().len(), 1);
    assert_eq!(marc.run(&["settings", "calibrate"]).code, 2);
    assert_eq!(
        marc.run(&[
            "settings",
            "calibrate",
            "Q",
            "--commanded",
            "1",
            "--measured",
            "1"
        ])
        .code,
        2
    );
    assert_eq!(
        marc.run(&["settings", "calibrate", "X", "--commanded", "100"])
            .code,
        2
    );
    let zero = marc.run(&[
        "settings",
        "calibrate",
        "X",
        "--commanded",
        "100",
        "--measured",
        "0",
    ]);
    assert_eq!(zero.code, 1);
    assert!(zero.err.contains("A positive number"), "{}", zero.err);
}
