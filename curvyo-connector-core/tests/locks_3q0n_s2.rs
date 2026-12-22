//! `specs/3q0n` slice 2 (ADR xw54), core part: the messages and error codes of locks, the access
//! rows, the rule of who sets and lifts a lock, and `[locks]` in the configuration.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeMap;

use common::fixture;
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ErrorCode, LockChange, LockEntry, Message, Mode, Role, SettingKey,
    SettingLock, SettingResult, SettingsTable, WriteOutcome, admit, decode, encode, is_host_local,
    lock_change,
};

fn key(n: u16) -> SettingKey {
    SettingKey::of(n)
}

/// S2-C1, S2-C4, S2-C5 (message shapes): the lock messages, `Locked` as a row's result and the two
/// new error codes match their goldens, and decode back.
#[test]
fn s2_c01_the_lock_messages_and_the_locked_result_match_their_goldens() {
    let mut table = SettingsTable::default();
    table.insert(
        key(110),
        curvyo_connector_core::SettingText::new("500.000").unwrap(),
    );
    table.insert(
        key(111),
        curvyo_connector_core::SettingText::new("4000.000").unwrap(),
    );
    let cases = [
        (
            "lock_settings",
            Message::LockSettings {
                keys: vec![key(110), key(111)],
                all: false,
            },
        ),
        (
            "lock_settings_all",
            Message::LockSettings {
                keys: Vec::new(),
                all: true,
            },
        ),
        (
            "unlock_settings",
            Message::UnlockSettings {
                keys: vec![key(110)],
                all: false,
            },
        ),
        (
            "unlock_settings_all",
            Message::UnlockSettings {
                keys: Vec::new(),
                all: true,
            },
        ),
        ("get_settings_locks", Message::GetSettingsLocks),
        (
            "settings_locks",
            Message::SettingsLocks {
                locks: vec![
                    SettingLock {
                        key: key(110),
                        by: Some("Marc".into()),
                        at: Some("2026-12-13T14:05:00Z".into()),
                    },
                    SettingLock {
                        key: key(111),
                        by: None,
                        at: None,
                    },
                ],
                known: 74,
            },
        ),
        (
            "settings_written_locked",
            Message::SettingsWritten {
                results: vec![
                    SettingResult {
                        key: key(110),
                        outcome: WriteOutcome::Locked,
                    },
                    SettingResult {
                        key: key(111),
                        outcome: WriteOutcome::Written,
                    },
                ],
                table,
                file: None,
            },
        ),
    ];
    for (name, message) in cases {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
    assert_eq!(
        ErrorCode::ALL[18..20],
        [ErrorCode::LockedAtConnector, ErrorCode::UnlockLocalOnly]
    );
}

/// S2-C3: a member's `WriteSettings` and lock calls get `OwnerRequired` (nothing waits for an
/// owner: the access table refuses them before the hub sees them); reading the locks, and what a
/// member does today (Pause, Stop, Start, Resume, Home, a job), pass as before.
#[test]
fn s2_c03_a_member_may_not_write_or_lock_but_does_everything_else_as_before() {
    let member = Some(Role::Member);
    let owner = Some(Role::Owner);
    let id = uuid::Uuid::nil();
    for message in [
        Message::WriteSettings {
            rows: Vec::new(),
            reason: None,
            file_base: None,
        },
        Message::LockSettings {
            keys: Vec::new(),
            all: true,
        },
        Message::UnlockSettings {
            keys: Vec::new(),
            all: true,
        },
    ] {
        assert_eq!(
            admit(Mode::Configured, member, &message),
            Err(ErrorCode::OwnerRequired),
            "{message:?}"
        );
        assert_eq!(
            admit(Mode::Configured, owner, &message),
            Ok(()),
            "{message:?}"
        );
    }
    for message in [
        Message::GetSettingsLocks,
        Message::ReadSettings,
        Message::Pause,
        Message::Stop,
        Message::Start { job_id: id },
        Message::Resume { skip_addons: false },
        Message::Home,
    ] {
        assert_eq!(
            admit(Mode::Configured, member, &message),
            Ok(()),
            "{message:?}"
        );
    }
    assert_eq!(
        admit(Mode::Configured, None, &Message::GetSettingsLocks),
        Err(ErrorCode::PairingRequired)
    );
}

/// S2-C6: lifting from a connection that is neither loopback nor the host's own address is
/// `UnlockLocalOnly`; setting from there is taken.
#[test]
fn s2_c06_lifting_from_a_remote_peer_is_refused_and_setting_is_not() {
    let host: std::net::IpAddr = "192.168.1.20".parse().unwrap();
    for remote in ["192.168.1.21", "10.0.0.5", "2001:db8::1"] {
        let local = is_host_local(remote.parse().unwrap(), host);
        assert!(!local, "{remote}");
        assert_eq!(
            lock_change(
                LockChange::Remove,
                Some(Role::Owner),
                ClientKind::Ctl,
                local
            ),
            Err(ErrorCode::UnlockLocalOnly)
        );
        assert_eq!(
            lock_change(LockChange::Add, Some(Role::Owner), ClientKind::Ctl, local),
            Ok(())
        );
    }
}

/// S2-C7: lifting from loopback, or from the host's own address, by `curvyoctl` is taken.
#[test]
fn s2_c07_lifting_from_the_host_by_curvyoctl_is_taken() {
    let host: std::net::IpAddr = "192.168.1.20".parse().unwrap();
    for here in ["127.0.0.1", "::1", "::ffff:127.0.0.1", "192.168.1.20"] {
        let local = is_host_local(here.parse().unwrap(), host);
        assert!(local, "{here}");
        assert_eq!(
            lock_change(
                LockChange::Remove,
                Some(Role::Owner),
                ClientKind::Ctl,
                local
            ),
            Ok(())
        );
    }
    // No roles in foreground mode: the same rule without the role step.
    assert_eq!(
        lock_change(LockChange::Remove, None, ClientKind::Ctl, true),
        Ok(())
    );
}

/// S2-C8: the app may neither set nor lift, from a local address or not.
#[test]
fn s2_c08_the_app_gets_locked_at_connector_for_both_calls() {
    for local in [true, false] {
        for change in [LockChange::Add, LockChange::Remove] {
            assert_eq!(
                lock_change(change, Some(Role::Owner), ClientKind::App, local),
                Err(ErrorCode::LockedAtConnector),
                "{change:?} local={local}"
            );
        }
    }
    assert_eq!(
        ClientKind::from_software("curvyo-app"),
        ClientKind::App,
        "the app's Hello"
    );
    assert_eq!(ClientKind::from_software("curvyoctl"), ClientKind::Ctl);
}

fn fake_config() -> ConnectorConfig {
    serde_json::from_str(&fixture("config/connector_fake.json")).unwrap()
}

/// S2-C9: `[locks]` raises the format to 5 and nothing else does; a file without locks keeps its
/// format and its bytes (migration); a hand-written `{}` is a valid entry; the golden decodes and
/// encodes back byte for byte.
#[test]
fn s2_c09_locks_in_the_configuration_raise_the_format_to_five() {
    let plain = fake_config();
    assert_eq!(plain.needed_format(), 1);
    assert!(!serde_json::to_string(&plain).unwrap().contains("locks"));

    let golden = fixture("config/connector_locks.json");
    let locked: ConnectorConfig = serde_json::from_str(&golden).unwrap();
    locked.validate().unwrap();
    assert_eq!(locked.format, 5);
    assert_eq!(locked.needed_format(), 5);
    assert_eq!(serde_json::to_string(&locked).unwrap(), golden);
    assert_eq!(locked.locks[&key(111)], LockEntry::default());
    assert_eq!(locked.locks[&key(110)].by.as_deref(), Some("Marc"));

    let mut added = fake_config();
    added.locks.insert(key(32), LockEntry::default());
    assert_eq!(added.needed_format(), 5);
    assert_eq!(added.with_needed_format().format, 5);

    // A format 4 file with a lock is the one an older version cannot read; this version names
    // nothing newer than 5.
    let mut newer = locked.clone();
    newer.format = 11;
    assert!(
        newer
            .validate()
            .unwrap_err()
            .to_string()
            .contains("newer version")
    );
}

/// S2-C9: a lock needs a `$` key, texts of a sane size, and at most 1,000 of them.
#[test]
fn s2_c09_a_bad_lock_is_refused_with_its_field() {
    let bad_key = golden_with(r#""locks":{"X":{}}"#);
    assert!(serde_json::from_str::<ConnectorConfig>(&bad_key).is_err());
    let unknown = golden_with(r#""locks":{"$110":{"why":"x"}}"#);
    assert!(serde_json::from_str::<ConnectorConfig>(&unknown).is_err());

    let mut config = fake_config();
    config.format = 5;
    config.locks.insert(
        key(110),
        LockEntry {
            by: Some(String::new()),
            at: None,
        },
    );
    assert_eq!(config.validate().unwrap_err().field, "locks.$110.by");

    config.locks = (0..1001).map(|n| (key(n), LockEntry::default())).collect();
    assert_eq!(config.validate().unwrap_err().field, "locks");
    config.locks = (0..1000)
        .map(|n| (key(n), LockEntry::default()))
        .collect::<BTreeMap<_, _>>();
    config.validate().unwrap();
}

fn golden_with(extra: &str) -> String {
    let base = fixture("config/connector_fake.json");
    base.replacen("{\"format\":1", &format!("{{{extra},\"format\":5"), 1)
}

/// ADR xw54 decision 6: the app's own launch settings edit an existing configuration in place and
/// carry `[locks]` through unchanged.
#[test]
fn s2_c09_the_apps_config_writer_keeps_the_locks() {
    let mut existing = fake_config();
    existing.locks.insert(
        key(110),
        LockEntry {
            by: Some("Marc".into()),
            at: Some("2026-12-13T14:05:00Z".into()),
        },
    );
    let settings = curvyo_connector_core::LocalSettings::from_config(&existing);
    let written = settings.apply(Some(existing.clone()), "workshop");
    assert_eq!(written.locks, existing.locks);
    assert_eq!(written.format, 5);
}
