//! `specs/3q0n` slice 2 (ADR xw54) at the connector: a locked row sends no byte to the virtual
//! GRBL, who may set and lift a lock, `[locks]` in `connector.toml`, and `ApplyConfig` keeping them.
//! Waiting is by message, never by sleep.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;
use std::time::Instant;

use common::WAIT;
use common::virtual_pty::{VirtualPty, connected_with_ctl};
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ConnectorMachine, ControllerConfig, ErrorCode, LockEntry, Message,
    Peer, Role, SettingKey, SettingWrite, WriteOutcome, WriteValue,
};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::config_file;
use curvyo_connector_io::connector::Connector;
use curvyo_connector_io::hub::{ControllerChoice, HubMode, HubSettings, Origin};

fn key(n: u16) -> SettingKey {
    SettingKey::of(n)
}

fn row(n: u16, value: &str) -> SettingWrite {
    SettingWrite {
        key: key(n),
        value: WriteValue::new(value).unwrap(),
        base: None,
    }
}

fn ask(c: &mut Connection, message: &Message) -> Message {
    c.request(message, Instant::now() + WAIT).unwrap()
}

fn lock(c: &mut Connection, keys: &[u16]) -> Message {
    ask(
        c,
        &Message::LockSettings {
            keys: keys.iter().copied().map(key).collect(),
            all: false,
        },
    )
}

/// The bytes the connector wrote, without the realtime status poll `?` (polls come and go with the load).
fn sent(pty: &VirtualPty) -> Vec<u8> {
    pty.received
        .lock()
        .unwrap()
        .iter()
        .copied()
        .filter(|b| *b != b'?')
        .collect()
}

fn results(answer: Message) -> Vec<(String, WriteOutcome)> {
    let Message::SettingsWritten { results, .. } = answer else {
        panic!("{answer:?}");
    };
    results
        .into_iter()
        .map(|r| (r.key.to_string(), r.outcome))
        .collect()
}

fn locks_of(answer: &Message) -> Vec<String> {
    let Message::SettingsLocks { locks, .. } = answer else {
        panic!("{answer:?}");
    };
    locks.iter().map(|l| l.key.to_string()).collect()
}

/// S2-C1: a write that holds only locked rows is answered `Locked` per row and not one byte
/// reaches the controller for it, even a `$$`; what was locked stays at its value.
#[test]
fn s2_c01_a_locked_row_sends_zero_bytes() {
    connected_with_ctl(|app, ctl, pty, _| {
        assert_eq!(locks_of(&lock(ctl, &[110, 111])), ["$110", "$111"]);
        let before = sent(pty);
        let answer = ask(
            app,
            &Message::WriteSettings {
                rows: vec![row(110, "5000"), row(111, "4000")],
                reason: None,
                file_base: None,
            },
        );
        assert_eq!(
            results(answer),
            [
                ("$110".to_owned(), WriteOutcome::Locked),
                ("$111".to_owned(), WriteOutcome::Locked)
            ]
        );
        assert_eq!(sent(pty), before, "no byte went to the controller");
        let Message::SettingsRead { table, .. } = ask(app, &Message::ReadSettings) else {
            panic!("not read");
        };
        assert_eq!(table.get(&key(110)).unwrap().to_string(), "500.000");
    });
}

/// S2-C2: a mixed write sends exactly the unlocked rows, one result per row in the request's
/// order, and the locked key's `=` line is not in the bytes at all.
#[test]
fn s2_c02_a_mixed_write_sends_exactly_the_unlocked_rows() {
    connected_with_ctl(|app, ctl, pty, _| {
        lock(ctl, &[111]);
        let answer = ask(
            app,
            &Message::WriteSettings {
                rows: vec![row(110, "5000"), row(111, "4000"), row(112, "300")],
                reason: None,
                file_base: None,
            },
        );
        assert_eq!(
            results(answer),
            [
                ("$110".to_owned(), WriteOutcome::Written),
                ("$111".to_owned(), WriteOutcome::Locked),
                ("$112".to_owned(), WriteOutcome::Written)
            ]
        );
        let bytes = String::from_utf8(sent(pty)).unwrap();
        let lines: Vec<&str> = bytes.lines().filter(|l| l.contains('=')).collect();
        assert_eq!(lines, ["$110=5000", "$112=300"]);
        assert!(!bytes.contains("$111="));
    });
}

/// The connector is the last gate for every writer: a value outside the key's range is `Refused`
/// with the range in words before any byte, the other rows are still written, and an unknown key
/// (a grblHAL extra) is not judged here. The app, `curvyoctl` and a calibration write take the same
/// path.
#[test]
fn s2_every_writer_meets_the_one_range_check() {
    use curvyo_connector_core::WriteReason;
    connected_with_ctl(|app, ctl, pty, _| {
        let refused = |text: &str| WriteOutcome::Refused {
            text: text.to_owned(),
        };
        for step in 0..3 {
            let (writer, reason): (&mut Connection, Option<WriteReason>) = match step {
                0 => (&mut *app, None),
                1 => (&mut *ctl, None),
                _ => (&mut *ctl, Some(WriteReason::Calibration)),
            };
            let mark = sent(pty).len();
            let answer = ask(
                writer,
                &Message::WriteSettings {
                    rows: vec![
                        row(100, "0"),
                        row(101, "-250"),
                        row(130, &(555 + step).to_string()),
                        row(102, "0.000"),
                    ],
                    reason,
                    file_base: None,
                },
            );
            assert_eq!(
                results(answer),
                [
                    ("$100".to_owned(), refused("More than 0 and up to 100,000")),
                    ("$101".to_owned(), refused("More than 0 and up to 100,000")),
                    ("$130".to_owned(), WriteOutcome::Written),
                    ("$102".to_owned(), refused("More than 0 and up to 100,000")),
                ]
            );
            let bytes = String::from_utf8(sent(pty)[mark..].to_vec()).unwrap();
            let lines: Vec<&str> = bytes.lines().filter(|l| l.contains('=')).collect();
            assert!(
                !lines.iter().any(|l| l.starts_with("$100=")
                    || l.starts_with("$101=")
                    || l.starts_with("$102=")),
                "{lines:?}"
            );
        }
        // Every row refused: not one byte.
        let before = sent(pty);
        let answer = ask(
            app,
            &Message::WriteSettings {
                rows: vec![row(110, "0")],
                reason: None,
                file_base: None,
            },
        );
        assert_eq!(
            results(answer),
            [(
                "$110".to_owned(),
                refused("More than 0 and up to 1,000,000")
            )]
        );
        assert_eq!(sent(pty), before);
    });
}

/// S2-C4: `lock` holds the lock, `GetSettingsLocks` lists who set it and when and how many keys
/// the connector knows, and each call is one `admin.log` line with client and keys.
#[test]
fn s2_c04_locks_list_who_and_when_and_are_logged() {
    connected_with_ctl(|app, ctl, _, state| {
        assert!(matches!(
            ask(app, &Message::ReadSettings),
            Message::SettingsRead { .. }
        ));
        lock(ctl, &[110]);
        let Message::SettingsLocks { locks, known } = ask(ctl, &Message::GetSettingsLocks) else {
            panic!("no locks");
        };
        assert!(known > 20, "the read table has its rows: {known}");
        assert_eq!(locks.len(), 1);
        assert_eq!(locks[0].key, key(110));
        assert_eq!(locks[0].by.as_deref(), Some("curvyoctl@test"));
        let at = locks[0].at.as_deref().unwrap();
        assert!(at.ends_with('Z') && at.len() == 20, "{at}");
        // The app's next read says so too.
        let Message::SettingsRead { locks, .. } = ask(app, &Message::ReadSettings) else {
            panic!("not read");
        };
        assert_eq!(locks.len(), 1);
        ask(
            ctl,
            &Message::UnlockSettings {
                keys: vec![key(110)],
                all: false,
            },
        );
        let log = std::fs::read_to_string(state.join("admin.log"))
            .map(|t| curvyo_connector_core::log_chain::entries(&t))
            .unwrap();
        let lines: Vec<Vec<&str>> = log
            .lines()
            .filter(|l| l.contains("settings-"))
            .map(|l| l.split('\t').collect())
            .collect();
        assert_eq!(lines.len(), 2, "{log}");
        assert_eq!(
            &lines[0][1..],
            ["settings-locked", "curvyoctl@test", "$110", "local"]
        );
        assert_eq!(
            &lines[1][1..],
            ["settings-unlocked", "curvyoctl@test", "$110", "local"]
        );
    });
}

/// S2-C5: `lock --all` locks every key of the table read last, as per-key entries; a key the table
/// does not hold is not locked; `unlock --all` removes every entry. Without a read it says so.
#[test]
fn s2_c05_lock_all_locks_every_row_of_the_table() {
    connected_with_ctl(|app, ctl, _, _| {
        let all = Message::LockSettings {
            keys: Vec::new(),
            all: true,
        };
        let Message::Error { code, .. } = ask(ctl, &all) else {
            panic!("locked without a table");
        };
        assert_eq!(code, ErrorCode::NotRead);

        let Message::SettingsRead { table, .. } = ask(app, &Message::ReadSettings) else {
            panic!("not read");
        };
        let Message::SettingsLocks { locks, known } = ask(ctl, &all) else {
            panic!("not locked");
        };
        assert_eq!(locks.len(), table.len());
        assert_eq!(known as usize, table.len());
        assert!(!locks.iter().any(|l| l.key == key(999)));
        let Message::SettingsLocks { locks, .. } = ask(
            ctl,
            &Message::UnlockSettings {
                keys: Vec::new(),
                all: true,
            },
        ) else {
            panic!("not unlocked");
        };
        assert_eq!(locks, []);
    });
}

/// S2-C7 at the wire: `curvyoctl` from the loopback lifts a lock.
#[test]
fn s2_c07_curvyoctl_on_the_host_lifts_a_lock() {
    connected_with_ctl(|_, ctl, _, _| {
        lock(ctl, &[110, 111]);
        let answer = ask(
            ctl,
            &Message::UnlockSettings {
                keys: vec![key(110)],
                all: false,
            },
        );
        assert_eq!(locks_of(&answer), ["$111"]);
    });
}

/// S2-C8 at the wire: the app is refused both calls, even from the loopback, and nothing changes.
#[test]
fn s2_c08_the_app_may_neither_set_nor_lift_a_lock() {
    connected_with_ctl(|app, ctl, _, _| {
        lock(ctl, &[110]);
        for message in [
            Message::LockSettings {
                keys: vec![key(111)],
                all: false,
            },
            Message::UnlockSettings {
                keys: vec![key(110)],
                all: false,
            },
            Message::UnlockSettings {
                keys: Vec::new(),
                all: true,
            },
        ] {
            let Message::Error { code, message } = ask(app, &message) else {
                panic!("{message:?} was taken");
            };
            assert_eq!(code, ErrorCode::LockedAtConnector);
            assert!(message.contains("curvyoctl"), "{message}");
        }
        assert_eq!(
            locks_of(&ask(app, &Message::GetSettingsLocks)),
            ["$110"],
            "the app can read the locks"
        );
    });
}

// ---- the connector with a state directory: configured mode, restarts, ApplyConfig ----

fn hub_in(dir: &std::path::Path) -> Connector {
    let identity = curvyo_connector_io::identity::load_or_create(dir).unwrap();
    let (connector, _notices) = Connector::new(
        HubSettings {
            state_dir: dir.to_owned(),
            controller: ControllerChoice::None,
            require_local_start: false,
            connector_name: "workshop-pi".into(),
            spki: identity.spki,
        },
        Instant::now(),
    );
    connector
}

fn config() -> ConnectorConfig {
    ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "workshop-laser".into(),
            require_home: false,
            fixed: false,
            controller: ControllerConfig::Fake {
                lines_per_second: 20,
                alarm_at_line: None,
                spindle: false,
            },
            addons: Vec::new(),
            locks: BTreeMap::new(),
            inputs: Vec::new(),
        }],
        format: 1,
        name: "workshop-laser".into(),
        owner: None,
        listen: None,
        log_level: curvyo_connector_core::LogLevel::Info,
        advertise: true,
    }
}

const CTL_HERE: Origin = Origin {
    kind: ClientKind::Ctl,
    local: true,
};
const CTL_REMOTE: Origin = Origin {
    kind: ClientKind::Ctl,
    local: false,
};
const APP_HERE: Origin = Origin {
    kind: ClientKind::App,
    local: true,
};

fn owner() -> Peer {
    Peer::new("Marc", Role::Owner)
}

fn configured_hub(dir: &std::path::Path) -> Connector {
    let connector = hub_in(dir);
    config_file::store(dir, &config()).unwrap();
    connector.set_mode(HubMode::Configured(Box::new(config())));
    connector
}

/// S2-C6 at the connector: a lift from a peer that is not local is `UnlockLocalOnly` naming the host,
/// and the lock stays; setting from there is taken.
#[test]
fn s2_c06_a_remote_unlock_is_refused_naming_the_host_and_the_lock_stays() {
    let dir = tempfile::tempdir().unwrap();
    let connector = configured_hub(dir.path());
    let set = connector
        .first()
        .lock_settings(vec![key(110)], false, &owner(), CTL_REMOTE);
    assert!(matches!(set, Message::SettingsLocks { .. }), "{set:?}");
    for all in [false, true] {
        let keys = if all { Vec::new() } else { vec![key(110)] };
        let Message::Error { code, message } =
            connector
                .first()
                .unlock_settings(keys, all, &owner(), CTL_REMOTE)
        else {
            panic!("lifted from a remote peer");
        };
        assert_eq!(code, ErrorCode::UnlockLocalOnly);
        assert!(message.contains("workshop-laser"), "{message}");
    }
    assert_eq!(locks_of(&connector.first().settings_locks()), ["$110"]);
    let lifted = connector
        .first()
        .unlock_settings(vec![key(110)], false, &owner(), CTL_HERE);
    assert_eq!(locks_of(&lifted), [] as [&str; 0]);
}

/// S2-C3 at the connector: a member's lock call is refused with `OwnerRequired`.
#[test]
fn s2_c03_a_members_lock_call_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let connector = configured_hub(dir.path());
    let member = Peer::new("Phone", Role::Member);
    let Message::Error { code, .. } =
        connector
            .first()
            .lock_settings(vec![key(110)], false, &member, CTL_HERE)
    else {
        panic!("a member locked");
    };
    assert_eq!(code, ErrorCode::OwnerRequired);
}

/// S2-C10: in configured mode a lock is in `connector.toml` at once and a new connector on the same
/// directory holds it after a restart; a hand edit is picked up the same way.
#[test]
fn s2_c10_locks_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    {
        let connector = configured_hub(dir.path());
        connector
            .first()
            .lock_settings(vec![key(110), key(111)], false, &owner(), CTL_HERE);
    }
    let text = std::fs::read_to_string(dir.path().join("connector.toml")).unwrap();
    assert!(text.starts_with("format = 12\n"), "{text}");
    let connector = hub_in(dir.path());
    connector.set_mode(HubMode::Configured(Box::new(
        config_file::load(dir.path()).unwrap().unwrap(),
    )));
    assert_eq!(
        locks_of(&connector.first().settings_locks()),
        ["$110", "$111"]
    );
    let Message::SettingsLocks { locks, .. } = connector.first().settings_locks() else {
        panic!();
    };
    assert_eq!(locks[0].by.as_deref(), Some("Marc"));
}

/// S2-C9: a `[locks]` section written by hand is read at the start and shown; `{}` is valid.
#[test]
fn s2_c09_a_hand_written_locks_section_is_picked_up_at_the_start() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("connector.toml"),
        include_str!("fixtures/config/connector_locks.toml"),
    )
    .unwrap();
    let connector = hub_in(dir.path());
    let loaded = config_file::load(dir.path()).unwrap().unwrap();
    assert_eq!(loaded.format, 5);
    connector.set_mode(HubMode::Configured(Box::new(loaded)));
    let Message::SettingsLocks { locks, .. } = connector.first().settings_locks() else {
        panic!();
    };
    assert_eq!(locks.len(), 2);
    assert_eq!(locks[0].by.as_deref(), Some("Marc"));
    assert_eq!(locks[1].by, None);
}

/// S2-C9 migration: a format 4 file has no locks and is written back without any; the golden
/// round-trips through `parse` and `to_text`.
#[test]
fn s2_c09_the_config_format_migrates_and_the_golden_round_trips() {
    let old = include_str!("fixtures/config/connector_addons.toml");
    let parsed = config_file::parse(old).unwrap();
    assert_eq!(parsed.format, 4);
    assert!(parsed.machines[0].locks.is_empty());
    // Written back it is the same configuration in the current format, with no `[locks]`.
    let written = config_file::to_text(&parsed);
    assert!(written.starts_with("format = 12\n") && !written.contains("locks"));
    assert_eq!(config_file::parse(&written).unwrap(), parsed);

    let golden = include_str!("fixtures/config/v12/connector_locks.toml");
    let parsed = config_file::parse(golden).unwrap();
    assert_eq!(config_file::to_text(&parsed), golden);
    assert_eq!(parsed.machines[0].locks[&key(111)], LockEntry::default());
}

/// ADR xw54 decision 6 (`ApplyConfig`): a config with the same locks passes for any owner; adding
/// needs `curvyoctl`, removing needs `curvyoctl` on the host; a refusal applies nothing.
#[test]
fn s2_c09_apply_config_cannot_change_the_locks_but_as_lock_and_unlock_would() {
    let dir = tempfile::tempdir().unwrap();
    let connector = configured_hub(dir.path());
    let peer: std::net::IpAddr = "192.168.1.30".parse().unwrap();
    let now = Instant::now();
    let apply = |config: ConnectorConfig, origin: Origin| {
        connector.apply_config(config, "Marc", Some(&owner()), peer, origin, now)
    };
    let mut locked = config();
    locked.machines[0]
        .locks
        .insert(key(110), LockEntry::default());
    // The app adds: refused.
    assert_eq!(
        apply(locked.clone(), APP_HERE).unwrap_err().code,
        ErrorCode::LockedAtConnector
    );
    assert_eq!(
        locks_of(&connector.first().settings_locks()),
        [] as [&str; 0]
    );
    // curvyoctl adds from anywhere.
    apply(locked.clone(), CTL_REMOTE).unwrap();
    assert_eq!(locks_of(&connector.first().settings_locks()), ["$110"]);
    // The app writes the same locks back (a read, edit and apply round trip): taken.
    let mut renamed = locked.clone();
    renamed.name = "workshop-two".into();
    apply(renamed, Origin::default()).unwrap();
    assert_eq!(locks_of(&connector.first().settings_locks()), ["$110"]);
    // Dropping the lock from the app, or from a remote curvyoctl: refused, the lock stays.
    assert_eq!(
        apply(config(), APP_HERE).unwrap_err().code,
        ErrorCode::LockedAtConnector
    );
    assert_eq!(
        apply(config(), CTL_REMOTE).unwrap_err().code,
        ErrorCode::UnlockLocalOnly
    );
    assert_eq!(locks_of(&connector.first().settings_locks()), ["$110"]);
    // curvyoctl on the host may.
    apply(config(), CTL_HERE).unwrap();
    assert_eq!(
        locks_of(&connector.first().settings_locks()),
        [] as [&str; 0]
    );
}
