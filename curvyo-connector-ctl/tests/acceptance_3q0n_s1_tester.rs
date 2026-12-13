//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 1 written by the tester from the
//! criteria alone (S1-C15 to S1-C18): `curvyoctl settings get|set|export|import|diff` against a
//! configured connector driving the virtual GRBL, whose every received byte is kept.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Instant;

mod common;

use common::virtual_tcp::VirtualTcp;
use common::{Computer, Connector, WAIT, computer, connector, grbl_config};
use curvyo_connector_core::virtual_grbl::GrblSettings;
use curvyo_connector_core::{CATALOGUE, SettingKey};

struct Rig {
    machine: VirtualTcp,
    marc: Computer,
    _connector: Connector,
}

fn rig() -> Rig {
    let machine = VirtualTcp::start();
    let connector = connector();
    let mut marc = computer("marc-laptop");
    std::fs::write(&marc.config, grbl_config(&machine)).unwrap();
    marc.setup(&connector);
    // Poll on the condition: the connector answers a read once its controller is Idle.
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
        _connector: connector,
    }
}

fn file(rig: &Rig, name: &str) -> String {
    rig.marc.home.path().join(name).display().to_string()
}

fn put(rig: &Rig, name: &str, text: &str) -> String {
    let path = file(rig, name);
    std::fs::write(&path, text).unwrap();
    path
}

fn listing() -> Vec<String> {
    GrblSettings::default().listing()
}

/// S1-C15: `get` prints the `$$` shape, every row, sorted by number, and nothing is written.
#[test]
fn s1_c15_get_prints_the_dollar_dollar_shape() {
    let mut rig = rig();
    let out = rig.marc.ok(&["settings", "get"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines,
        listing().iter().map(String::as_str).collect::<Vec<_>>()
    );
    let numbers: Vec<u16> = lines
        .iter()
        .map(|l| l[1..].split('=').next().unwrap().parse().unwrap())
        .collect();
    assert!(numbers.windows(2).all(|w| w[0] < w[1]), "{numbers:?}");
    assert!(rig.machine.writes().is_empty(), "settings check");
}

/// S1-C15: restricted to the keys named, with or without the `$`, in the order of the table.
#[test]
fn s1_c15_get_is_restricted_to_the_keys_named() {
    let mut rig = rig();
    let all = listing();
    let pick = |n: &str| {
        all.iter()
            .find(|l| l.starts_with(&format!("${n}=")))
            .unwrap()
            .clone()
    };
    let out = rig.marc.ok(&["settings", "get", "110", "$32"]);
    let mut want = [pick("32"), pick("110")].join("\n");
    want.push('\n');
    assert_eq!(out, want);
    // A key the controller did not answer is an error, not an empty row.
    let ran = rig.marc.run(&["settings", "get", "9999"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    assert_eq!(ran.out, "");
    // A word that is no key is a usage error.
    let ran = rig.marc.run(&["settings", "get", "abc"]);
    assert_eq!(ran.code, 2, "{ran:?}");
    assert!(rig.machine.writes().is_empty(), "settings check");
}

/// S1-C16: `set` writes exactly the rows named, prints a result per key.
#[test]
fn s1_c16_set_writes_the_named_rows_and_prints_a_result_per_key() {
    let mut rig = rig();
    let out = rig
        .marc
        .ok(&["settings", "set", "110=700", "$111=800.5", "112=600"]);
    assert_eq!(out.lines().count(), 3, "{out}");
    for (key, line) in ["$110", "$111", "$112"].iter().zip(out.lines()) {
        assert!(line.starts_with(key), "{line}");
        assert!(line.contains("written"), "{line}");
    }
    assert_eq!(rig.machine.writes(), ["$110=700", "$111=800.5", "$112=600"]);
    let now = rig.marc.ok(&["settings", "get", "110", "111"]);
    assert!(now.contains("$110=700"), "{now}");
    assert!(now.contains("$111=800.5"), "{now}");
    // The same again: nothing differs, nothing is sent, exit 0.
    let before = rig.machine.writes().len();
    let out = rig.marc.ok(&["settings", "set", "110=700.000"]);
    assert!(out.contains("unchanged"), "{out}");
    assert_eq!(rig.machine.writes().len(), before);
}

/// S1-C16 + the value rule: a value that is no decimal number is a usage error with zero bytes.
#[test]
fn s1_c16_set_never_sends_a_value_that_is_no_decimal_number() {
    let mut rig = rig();
    for bad in [
        "110=1e3", "110=abc", "110=1;$H", "110=", "110", "110=+5", "110=0x10", "110=1 2", "110=$H",
        "110=1=2", "110=--1", "110=.5",
    ] {
        let ran = rig.marc.run(&["settings", "set", bad]);
        assert_eq!(ran.code, 2, "{bad}: {ran:?}");
    }
    // One bad pair spoils the whole command: the good one is not written either.
    let ran = rig.marc.run(&["settings", "set", "111=800", "110=1e3"]);
    assert_eq!(ran.code, 2, "{ran:?}");
    let ran = rig.marc.run(&["settings", "set", "110=700", "110=800"]);
    assert_ne!(ran.code, 0, "a key twice: {ran:?}");
    assert!(
        rig.machine.writes().is_empty(),
        "{:?}",
        rig.machine.writes()
    );
    let ran = rig.marc.run(&["settings", "set"]);
    assert_eq!(ran.code, 2);
}

/// S1-C7 through ctl: `error:3` stops the write, exit 1, the controller's words are printed.
#[test]
fn s1_c7_set_stops_at_the_first_refusal_and_exits_nonzero() {
    let mut rig = rig();
    let ran = rig
        .marc
        .run(&["settings", "set", "110=700", "9999=1", "111=800"]);
    assert_eq!(ran.code, 1, "{ran:?}");
    let lines: Vec<&str> = ran.out.lines().collect();
    assert_eq!(lines.len(), 3, "{}", ran.out);
    assert!(lines[0].contains("written"));
    assert!(
        lines[1].contains("refused") && lines[1].contains('3'),
        "{}",
        lines[1]
    );
    assert!(lines[2].contains("not sent"), "{}", lines[2]);
    assert_eq!(rig.machine.writes(), ["$110=700", "$9999=1"]);
}

/// S1-C16: every setting the panel can write, `curvyoctl` can write (a table over the catalogue).
#[test]
fn s1_c16_every_writable_catalogue_key_can_be_set() {
    let mut rig = rig();
    let table = rig.marc.ok(&["settings", "get"]);
    let mut tried = 0;
    for entry in CATALOGUE.iter().filter(|e| e.writable) {
        let key = SettingKey::of(entry.number);
        let Some(line) = table.lines().find(|l| l.starts_with(&format!("{key}="))) else {
            continue; // not on the virtual GRBL (a grblHAL extra)
        };
        let current = line.split_once('=').unwrap().1;
        if current.parse::<f64>().is_err() {
            continue;
        }
        let ran = rig
            .marc
            .run(&["settings", "set", &format!("{}={current}", entry.number)]);
        assert_eq!(ran.code, 0, "${}: {ran:?}", entry.number);
        assert!(
            ran.out.contains("unchanged"),
            "${}: {}",
            entry.number,
            ran.out
        );
        tried += 1;
    }
    assert!(
        tried >= 20,
        "only {tried} writable keys were on the virtual GRBL"
    );
    assert!(rig.machine.writes().is_empty(), "settings check");
}

/// S1-C17: export writes the table as the panel's Save does (`$n=v`, sorted), nothing is written
/// to the machine; importing that file again changes nothing.
#[test]
fn s1_c17_export_then_import_of_the_same_file_writes_nothing() {
    let mut rig = rig();
    let path = file(&rig, "saved.txt");
    assert_eq!(rig.marc.ok(&["settings", "export", "-f", &path]), "");
    let saved = std::fs::read_to_string(&path).unwrap();
    assert_eq!(saved, rig.marc.ok(&["settings", "get"]));
    assert_eq!(
        saved.lines().map(str::to_owned).collect::<Vec<_>>(),
        listing()
    );
    let out = rig.marc.ok(&["settings", "import", "-f", &path]);
    assert_eq!(out, "");
    assert!(rig.machine.writes().is_empty(), "settings check");
    // The golden of the panel: a real `$$` of the Ortur imports without a byte for what matches.
    assert!(rig.marc.run(&["settings", "export"]).code == 2, "needs -f");
    let bad_dir = file(&rig, "no/such/dir/x.txt");
    assert_ne!(
        rig.marc.run(&["settings", "export", "-f", &bad_dir]).code,
        0
    );
}

/// S1-C17: import writes the differing rows only, sorted, through the one write rule (same bytes
/// as `set`), ignoring comments, blank lines, console noise and tolerance-equal spellings.
#[test]
fn s1_c17_import_writes_only_the_differing_rows() {
    let mut rig = rig();
    let path = put(
        &rig,
        "in.txt",
        "; my machine\n\n$111=500.0000\n$110=900\n<Idle|MPos:0,0,0>\nok\n$11=0.01\n$120 = 33\ngarbage\n",
    );
    let out = rig.marc.ok(&["settings", "import", "-f", &path]);
    assert_eq!(out.lines().count(), 2, "{out}");
    assert_eq!(rig.machine.writes(), ["$110=900", "$120=33"]);
    // The same import again: nothing differs now.
    let before = rig.machine.writes().len();
    assert_eq!(rig.marc.ok(&["settings", "import", "-f", &path]), "");
    assert_eq!(rig.machine.writes().len(), before);
}

/// S1-C17 + the value rule: a file value that is no plain number never reaches the controller;
/// the import says so and exits non-zero; the good rows of the file still go.
#[test]
fn s1_c17_import_never_sends_a_value_that_is_no_plain_number() {
    let mut rig = rig();
    let path = put(
        &rig,
        "evil.txt",
        "$110=9e2\n$111=1;$H\n$112=0x10\n$120=$H\n$121=+5\n$122=1 2\n$130=1\u{18}\n",
    );
    let resets = rig.machine.sent().matches('\u{18}').count(); // the connector's own start
    let ran = rig.marc.run(&["settings", "import", "-f", &path]);
    assert_ne!(ran.code, 0, "{ran:?}");
    assert!(
        rig.machine.writes().is_empty(),
        "{:?}",
        rig.machine.writes()
    );
    let sent = rig.machine.sent();
    assert!(!sent.contains("$H"), "{sent:?}");
    assert_eq!(sent.matches('\u{18}').count(), resets, "{sent:?}");
    // A mixed file: the number goes, the junk does not.
    let path = put(&rig, "mixed.txt", "$110=9e2\n$111=801\n");
    let ran = rig.marc.run(&["settings", "import", "-f", &path]);
    assert_ne!(ran.code, 0, "{ran:?}");
    assert_eq!(rig.machine.writes(), ["$111=801"]);
}

/// S1-C17/S1-C11: a file that is missing, empty or binary writes nothing.
#[test]
fn s1_c17_a_missing_empty_or_broken_file_writes_nothing() {
    let mut rig = rig();
    let missing = file(&rig, "absent.txt");
    assert_ne!(
        rig.marc.run(&["settings", "import", "-f", &missing]).code,
        0
    );
    assert_ne!(rig.marc.run(&["settings", "diff", "-f", &missing]).code, 0);
    let empty = put(&rig, "empty.txt", "");
    assert_eq!(rig.marc.ok(&["settings", "import", "-f", &empty]), "");
    let path = file(&rig, "binary.bin");
    std::fs::write(&path, [0_u8, 159, 146, 150, 255]).unwrap();
    let ran = rig.marc.run(&["settings", "import", "-f", &path]);
    assert_ne!(ran.code, 0, "not UTF-8: {ran:?}");
    assert!(rig.machine.writes().is_empty(), "settings check");
}

/// S1-C18: diff lists only the rows that differ beyond the tolerance, old and new, writes nothing.
#[test]
fn s1_c18_diff_prints_the_differing_rows_only_and_writes_nothing() {
    let mut rig = rig();
    let path = put(
        &rig,
        "d.txt",
        "$110=900\n$111=500.0004\n$11=0.0104\n$12=0.0026\n$130=300\n",
    );
    let out = rig.marc.ok(&["settings", "diff", "-f", &path]);
    let keys: Vec<&str> = out.lines().map(|l| l.split(':').next().unwrap()).collect();
    assert_eq!(keys, ["$12", "$110", "$130"], "{out}");
    let line_110 = out.lines().find(|l| l.starts_with("$110")).unwrap();
    assert!(
        line_110.contains("500") && line_110.contains("900"),
        "{line_110}"
    );
    assert!(rig.machine.writes().is_empty(), "settings check");
    // Identical file: empty output.
    let same = file(&rig, "same.txt");
    rig.marc.ok(&["settings", "export", "-f", &same]);
    assert_eq!(rig.marc.ok(&["settings", "diff", "-f", &same]), "");
    assert!(rig.marc.run(&["settings", "diff"]).code == 2, "needs -f");
}
