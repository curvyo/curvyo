//! `specs/0177` criterion 59, MM17: `running.json` says what the running connector listens on and
//! announces, whatever `connector.toml` says for the next start.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use common::service::{fake_config, service, service_in};
use curvyo_connector_core::{ConfigEdit, ConnectorFields, Message};
use curvyo_connector_io::config_file;
use curvyo_connector_io::running_file::{RUNNING_FILE, Running};

const WINDOW: Duration = Duration::from_mins(30);

#[test]
fn c59_running_json_names_the_port_in_use_until_the_exit() {
    let first = service();
    let (mut owner, token) = first.setup(20);
    let before = Running::read(first.dir.path()).unwrap();
    assert_eq!(before.listen, first.server.addr());

    // Another port and no announcement for the next start: both stay as they are until then.
    let from = ConnectorFields::of(&first.server.config().unwrap());
    let to = ConnectorFields {
        listen: Some("127.0.0.1:0".into()),
        advertise: false,
        ..from.clone()
    };
    let edits = vec![ConfigEdit::Connector { from, to }];
    let answer = owner
        .request(&Message::EditConfig { edits }, common::service::deadline())
        .unwrap();
    assert!(
        matches!(answer, Message::ConfigApplied { .. }),
        "{answer:?}"
    );
    assert_eq!(Running::read(first.dir.path()), Some(before));
    // It still answers there.
    drop((first.login(&token), owner));

    let dir = first.dir;
    first.server.close();
    drop(first.server);
    assert!(
        !dir.path().join(RUNNING_FILE).exists(),
        "gone with the exit"
    );
    let second = service_in(dir, WINDOW);
    let after = Running::read(second.dir.path()).unwrap();
    assert_eq!(after.listen, second.server.addr());
    assert!(!after.advertise, "read from the file at the start");
}

#[test]
fn c59_a_file_left_by_a_crash_counts_for_nothing_without_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    config_file::store(dir.path(), &fake_config(20)).unwrap();
    std::fs::write(
        dir.path().join(RUNNING_FILE),
        r#"{"listen":"127.0.0.1:1","advertise":true}"#,
    )
    .unwrap();
    std::fs::write(dir.path().join("lock"), "").unwrap();
    assert_eq!(Running::read(dir.path()), None);

    let started = service_in(dir, WINDOW);
    let running = Running::read(started.dir.path()).unwrap();
    assert_eq!(running.listen, started.server.addr());
}
