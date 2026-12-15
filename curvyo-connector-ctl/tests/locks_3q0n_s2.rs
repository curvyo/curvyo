//! `specs/3q0n` slice 2, S2-C4, S2-C5 and S2-C12: `curvyoctl settings lock|unlock|locks` run in
//! process against a connector whose controller is the virtual GRBL behind a recording TCP
//! listener; every writer meets the same lock.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::virtual_tcp::VirtualTcp;
use common::{
    Computer, app_login, app_pairs, code_of, computer, connector, grbl_config, wait_idle,
};
use curvyo_connector_core::{Message, SettingKey, SettingWrite, WriteOutcome, WriteValue};
use curvyo_connector_io::client::Connection;

/// A configured connector on a fresh virtual GRBL, idle, the owner's computer and an app that
/// is paired as an owner and greets as the app does.
fn rig() -> (VirtualTcp, common::Connector, Computer, Connection) {
    let machine = VirtualTcp::start();
    let connector = connector();
    let mut marc = computer("marc-laptop");
    std::fs::write(&marc.config, grbl_config(&machine)).unwrap();
    marc.setup(&connector);
    let code = code_of(&marc.ok(&["pair", "--name", "Watcher", "--owner"]));
    let mut app = app_login(&connector, &app_pairs(&connector, &code));
    wait_idle(&mut app);
    (machine, connector, marc, app)
}

fn app_write(app: &mut Connection, rows: &[(u16, &str)]) -> Vec<(String, WriteOutcome)> {
    let rows = rows
        .iter()
        .map(|(n, v)| SettingWrite {
            key: SettingKey::of(*n),
            value: WriteValue::new(v).unwrap(),
            base: None,
        })
        .collect();
    let answer = app
        .request(
            &Message::WriteSettings {
                rows,
                reason: None,
                file_base: None,
            },
            std::time::Instant::now() + common::WAIT,
        )
        .unwrap();
    let Message::SettingsWritten { results, .. } = answer else {
        panic!("{answer:?}");
    };
    results
        .into_iter()
        .map(|r| (r.key.to_string(), r.outcome))
        .collect()
}

/// S2-C4: `lock` names who and when in `locks`, with "n of m locked" once the table is known; the
/// calls are one `admin.log` line each.
#[test]
fn s2_c04_lock_and_locks_print_who_and_when_and_n_of_m() {
    let (_machine, connector, mut marc, _app) = rig();
    marc.ok(&["settings", "get"]);
    let out = marc.ok(&["settings", "lock", "$110", "$111"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(lines[0].starts_with("$110  X max rate  "), "{out}");
    assert!(lines[1].starts_with("$111  Y max rate  "), "{out}");
    assert!(lines[0].contains("curvyoctl@marc-laptop"), "{out}");
    let last = lines[2];
    assert!(
        last.starts_with("2 of ") && last.ends_with(" locked") && !last.contains("of 0"),
        "{out}"
    );
    assert_eq!(marc.ok(&["settings", "locks"]), out);
    marc.ok(&["settings", "unlock", "$110"]);
    let log = std::fs::read_to_string(connector.dir.path().join("admin.log")).unwrap();
    let kinds: Vec<&str> = log
        .lines()
        .filter_map(|l| l.split('\t').nth(1))
        .filter(|k| k.starts_with("settings-"))
        .collect();
    assert_eq!(kinds, ["settings-locked", "settings-unlocked"], "{log}");
}

/// S2-C5: `lock --all` locks every row the controller printed and says so; `unlock --all` lifts
/// them; the usage errors are exit 2.
#[test]
fn s2_c05_lock_all_and_unlock_all() {
    let (_machine, _connector, mut marc, _app) = rig();
    let rows = marc.ok(&["settings", "get"]).lines().count();
    let out = marc.ok(&["settings", "lock", "--all"]);
    assert_eq!(out.lines().count(), rows + 1, "{out}");
    assert!(
        out.ends_with(&format!("{rows} of {rows} locked\n")),
        "{out}"
    );
    let out = marc.ok(&["settings", "unlock", "--all"]);
    assert_eq!(out, format!("0 of {rows} locked\n"));
    for args in [
        &["settings", "lock"][..],
        &["settings", "unlock"],
        &["settings", "lock", "$110", "--all"],
    ] {
        assert_eq!(marc.run(args).code, 2, "{args:?}");
    }
}

/// S2-C9: the lock is shown in the app: the next read of the app carries it.
#[test]
fn s2_c09_the_app_sees_the_locks_in_its_read() {
    let (_machine, _connector, mut marc, mut app) = rig();
    marc.ok(&["settings", "lock", "$112"]);
    let answer = app
        .request(
            &Message::ReadSettings,
            std::time::Instant::now() + common::WAIT,
        )
        .unwrap();
    let Message::SettingsRead { locks, .. } = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(locks.len(), 1);
    assert_eq!(locks[0].key, SettingKey::of(112));
    assert_eq!(locks[0].by.as_deref(), Some("curvyoctl@marc-laptop"));
}

/// S2-C12: one test over every writer: the app's Write message (which Settings Write and the
/// assistant send), `curvyoctl settings set` and `import`. The locked key is never written and no
/// `$110=` byte reaches the controller; the unlocked key beside it is.
#[test]
fn s2_c12_every_writer_meets_the_same_lock() {
    let (machine, _connector, mut marc, mut app) = rig();
    marc.ok(&["settings", "lock", "$110"]);
    let before = machine.writes().len();

    // The app (Settings Write, the assistant).
    let results = app_write(&mut app, &[(110, "900"), (111, "800")]);
    assert_eq!(
        results,
        [
            ("$110".to_owned(), WriteOutcome::Locked),
            ("$111".to_owned(), WriteOutcome::Written)
        ]
    );
    // `curvyoctl settings set`.
    let ran = marc.run(&["settings", "set", "$110=700", "$112=300"]);
    assert_eq!(ran.code, 1);
    assert!(
        ran.out.contains("$110: not sent, locked at the connector"),
        "{}",
        ran.out
    );
    assert!(ran.out.contains("$112: written"), "{}", ran.out);
    // `curvyoctl settings import`.
    let file = marc.home.path().join("machine.txt");
    std::fs::write(&file, "$110=650\n$130=250\n").unwrap();
    let ran = marc.run(&["settings", "import", "-f", file.to_str().unwrap()]);
    assert_eq!(ran.code, 1);
    assert!(
        ran.out.contains("$110: not sent, locked at the connector"),
        "{}",
        ran.out
    );
    assert!(ran.out.contains("$130: written"), "{}", ran.out);

    let writes = machine.writes();
    assert_eq!(
        writes[before..],
        ["$111=800", "$112=300", "$130=250"],
        "the controller got the unlocked rows only"
    );
    assert!(!writes.iter().any(|l| l.starts_with("$110=")));
}

/// S2-C4: "n of m locked" is right on a connector that has read nothing yet (after its restart):
/// `locks` and `lock` read the table once, best effort.
#[test]
fn s2_c04_n_of_m_is_known_on_a_connector_that_has_not_read_yet() {
    let (_machine, _connector, mut marc, _app) = rig();
    let out = marc.ok(&["settings", "lock", "$110"]);
    let last = out.lines().last().unwrap();
    assert!(last.starts_with("1 of ") && !last.contains("of 0"), "{out}");
    assert_eq!(marc.ok(&["settings", "locks"]), out);
}
