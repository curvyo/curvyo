//! `specs/3q0n` slice 1, S1-C13 and S1-C15 to S1-C18: `curvyoctl settings` run in process against
//! a connector whose controller is the virtual GRBL behind a TCP listener that records every byte.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::virtual_tcp::VirtualTcp;
use common::{
    Computer, app_login, app_pairs, code_of, computer, connector, grbl_config, wait_idle,
};
use curvyo_connector_core::{
    CATALOGUE, ErrorCode, Message, SettingKey, SettingWrite, WriteValue, read_text, write_rows,
    write_text,
};

/// A configured connector on a fresh virtual GRBL, idle, and the owner's computer.
fn rig() -> (VirtualTcp, common::Connector, Computer) {
    rig_on(VirtualTcp::start())
}

/// [`rig`] on the machine given.
fn rig_on(machine: VirtualTcp) -> (VirtualTcp, common::Connector, Computer) {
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

/// S1-C15: `get` prints the `$$` shape, sorted by number, restricted to the keys named; what it
/// prints loads again (the panel's Load takes it).
#[test]
fn s1_c15_get_prints_the_table_in_the_dollar_dollar_shape() {
    let (machine, _connector, mut marc) = rig();
    let all = marc.ok(&["settings", "get"]);
    assert_eq!(all, golden("settings_get.txt"));
    let again = read_text(&all);
    assert_eq!(again.skipped_lines, Vec::<u32>::new());
    assert_eq!(write_text(&again.table, None), all);
    assert_eq!(
        marc.ok(&["settings", "get", "$110", "32"]),
        "$32=0\n$110=500.000\n"
    );
    let ran = marc.run(&["settings", "get", "$999"]);
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("does not list $999"), "{}", ran.err);
    assert_eq!(
        machine.writes(),
        Vec::<String>::new(),
        "a read writes nothing"
    );
}

/// `specs/0128` UX 4.5: `status` tells an owner where the controller is plugged in, although the
/// list of machines does not (`specs/0177` criterion 22).
#[test]
fn status_names_the_controllers_address_for_an_owner() {
    let (machine, _connector, mut marc) = rig();
    let status = marc.ok(&["status"]);
    let place = format!("on 127.0.0.1:{}\n", machine.port);
    assert!(status.contains(&place), "{status}");
}

/// S1-C16: `set` sends the panel's `WriteSettings`: a result per key, the refusal's words, exit 1
/// on a refusal; every writable key of the catalogue can be written.
#[test]
fn s1_c16_set_writes_and_prints_a_result_per_key() {
    let (machine, _connector, mut marc) = rig();
    assert_eq!(
        marc.ok(&["settings", "set", "$110=700", "$111=500"]),
        "$110: written\n$111: unchanged\n"
    );
    assert_eq!(machine.writes(), ["$110=700"]);
    let ran = marc.run(&["settings", "set", "$999=1", "$112=9"]);
    assert_eq!(ran.code, 1);
    assert!(ran.out.starts_with("$999: refused, error:3"), "{}", ran.out);
    assert!(ran.out.contains("$112: not sent"), "{}", ran.out);
    assert!(!machine.writes().iter().any(|l| l.starts_with("$112=")));
    // The usage errors are exit 2.
    assert_eq!(marc.run(&["settings", "set", "$110"]).code, 2);
    assert_eq!(marc.run(&["settings", "set", "$110=x"]).code, 2);
    assert_eq!(marc.run(&["settings"]).code, 2);
}

/// S1-C16, the table test: every setting the panel can write, `curvyoctl` writes.
#[test]
fn s1_c16_every_writable_key_of_the_catalogue_can_be_set() {
    let (_machine, _connector, mut marc) = rig();
    for entry in CATALOGUE.iter().filter(|e| e.always && e.writable) {
        // `$20` needs homing on; zero is every key's lowest and always taken.
        let value = if entry.number == 20 { "0" } else { "1" };
        let line = format!("${}={value}", entry.number);
        let ran = marc.run(&["settings", "set", &line]);
        assert_eq!(ran.code, 0, "{line}: {ran:?}");
    }
}

/// S1-C17: `export` writes the file the panel's Save writes; `import` sends the rows that differ
/// through the same rule as Write, byte for byte.
#[test]
fn s1_c17_export_and_import_use_the_panels_file_and_rows() {
    let (machine, _connector, mut marc) = rig();
    let file = marc.home.path().join("machine.txt");
    let path = file.to_str().unwrap();
    marc.ok(&["settings", "export", "-f", path]);
    let saved = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        saved,
        golden("settings_get.txt"),
        "the panel's Save writes this"
    );
    // A file with two changed rows, one in the tolerance, comments and a pasted console line.
    let edited = format!(
        "; mine\n{}ok\n",
        saved
            .replace("$110=500.000", "$110=900")
            .replace("$11=0.010", "$11=0.01")
            .replace("$32=0", "$32=1")
    );
    std::fs::write(&file, &edited).unwrap();
    let before = machine.writes().len();
    let out = marc.ok(&["settings", "import", "-f", path]);
    assert_eq!(out, "$32: written\n$110: written\n");
    let want = write_rows(&read_text(&saved).table, &read_text(&edited).table);
    let lines: Vec<String> = want
        .rows
        .iter()
        .map(|r: &SettingWrite| format!("{}={}", r.key, r.value.as_str()))
        .collect();
    assert_eq!(machine.writes()[before..], lines);
    assert_eq!(lines, ["$32=1", "$110=900"]);
}

/// S1-C18: `diff` prints only the rows that differ, old and new, and writes nothing.
#[test]
fn s1_c18_diff_prints_the_differing_rows_and_writes_nothing() {
    let (machine, _connector, mut marc) = rig();
    let file = marc.home.path().join("other.txt");
    std::fs::write(&file, "$110=900\n$11=0.01\n$300=Ortur\n").unwrap();
    let out = marc.ok(&["settings", "diff", "-f", file.to_str().unwrap()]);
    assert_eq!(out, "$110: 500.000 -> 900\n$300: (not listed) -> Ortur\n");
    assert_eq!(machine.writes(), Vec::<String>::new());
}

/// S1-C13: a member's `WriteSettings` is refused with `OwnerRequired`, nothing is written and no
/// request waits for an owner; the member may read.
#[test]
fn s1_c13_a_member_may_read_but_not_write() {
    let (machine, connector, mut marc) = rig();
    let code = code_of(&marc.ok(&["pair", "--name", "Phone"]));
    let mut phone = app_login(&connector, &app_pairs(&connector, &code));
    phone.send(&Message::ReadSettings).unwrap();
    let until = std::time::Instant::now() + common::WAIT;
    loop {
        match phone.recv_message(until).unwrap() {
            Message::SettingsRead { table, .. } => {
                assert!(!table.is_empty());
                break;
            }
            Message::Error { .. } => panic!("a member reads"),
            _ => {}
        }
    }
    let row = SettingWrite {
        key: SettingKey::of(110),
        value: WriteValue::new("900").unwrap(),
        base: None,
    };
    phone
        .send(&Message::WriteSettings {
            rows: vec![row],
            reason: None,
            file_base: None,
        })
        .unwrap();
    loop {
        match phone.recv_message(until).unwrap() {
            Message::Error { code, .. } => {
                assert_eq!(code, ErrorCode::OwnerRequired);
                break;
            }
            Message::SettingsWritten { .. } => panic!("a member must not write"),
            _ => {}
        }
    }
    assert_eq!(
        machine.writes(),
        Vec::<String>::new(),
        "{:?}",
        machine.sent()
    );
}

/// A value outside the catalogue's range that the machine already holds (`$110=0`) fails no
/// write that keeps it: `export` then `import` of the same text, and `set` of the same value,
/// exit 0 and write nothing.
#[test]
fn an_unchanged_row_outside_the_range_is_never_checked() {
    let mut settings = curvyo_connector_core::virtual_grbl::GrblSettings::default();
    settings.set(110, "0").unwrap();
    let (machine, _connector, mut marc) = rig_on(VirtualTcp::start_with(settings));
    let file = marc.home.path().join("machine.txt");
    let path = file.to_str().unwrap();
    marc.ok(&["settings", "export", "-f", path]);
    assert!(std::fs::read_to_string(&file).unwrap().contains("$110=0"));
    marc.ok(&["settings", "import", "-f", path]);
    assert_eq!(marc.ok(&["settings", "set", "$110=0"]), "$110: unchanged\n");
    assert_eq!(machine.writes(), Vec::<String>::new());
}
