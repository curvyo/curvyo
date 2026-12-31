//! Tests of the pairing commands against a real connector.

use super::*;
use crate::connector::{forget_record, record_name};
use crate::connector_dial::test_links::logged_in;
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings};
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::server::{RunningServer, ServerConfig};
use curvyo_storage_io::CredentialStore;

#[test]
fn the_record_is_kept_under_the_profile_id_and_forgetting_removes_only_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = CredentialStore::file(dir.path(), "pass").unwrap();
    store.set(&record_name("aaa"), b"one").unwrap();
    store.set(&record_name("bbb"), b"two").unwrap();
    forget_record(&store, "aaa").unwrap();
    forget_record(&store, "never").unwrap();
    assert!(store.get("connector/aaa").unwrap().is_none());
    assert!(store.get("connector/bbb").unwrap().is_some());
}

/// The customer's path: a bare IP literal in the address field, the connector on the port
/// the app falls back to (a free one here instead of 7447, the same code otherwise).
fn rig() -> (RunningServer, tempfile::TempDir, PairingRecord) {
    let dir = tempfile::tempdir().unwrap();
    let server = RunningServer::start(&ServerConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: dir.path().to_owned(),
        controller: ControllerChoice::Fake(FakeSettings {
            lines_per_second: 20,
            alarm_at_line: None,
            spindle: false,
        }),
        require_local_start: false,
        connector_name: "Test connector".to_owned(),
        issue_code: false,
    })
    .unwrap();
    let address = server.addr().to_string();
    let record = connect(&address, PinMode::Capture, CONNECT_TIMEOUT)
        .unwrap()
        .pair(
            &server.current_code().unwrap(),
            "test app",
            Instant::now() + CONNECT_TIMEOUT,
        )
        .unwrap();
    (server, dir, record)
}

/// The test of a profile that holds the connector's first machine.
fn test_of(address: &str, port: u16, record: &PairingRecord) -> TestAnswer {
    let opened = logged_in(address, port, record, &|_| {}).map_err(LinkError::from);
    let first = opened.as_ref().ok().map(|c| c.machines[0].id);
    run_test(opened, first)
}

#[test]
fn test_connection_with_a_bare_ip_reaches_the_connector_on_the_default_port() {
    let (server, _dir, record) = rig();
    let answer = test_of("127.0.0.1", server.addr().port(), &record);
    assert!(matches!(answer, TestAnswer::Connected { .. }), "{answer:?}");
}

#[test]
fn test_connection_of_an_unpaired_profile_tells_maintenance_mode_from_not_paired() {
    let (server, _dir, _record) = rig();
    let (answer, key) = run_test_unpaired("127.0.0.1", server.addr().port());
    assert!(key.is_none());
    assert!(
        matches!(
            answer,
            TestAnswer::Failed {
                error: LinkError::NotPaired
            }
        ),
        "{answer:?}"
    );
    let dir = tempfile::tempdir().unwrap();
    let service = RunningServer::start_service(&curvyo_connector_io::server::ServiceConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: dir.path().to_owned(),
        host_name: "workshop-pi".into(),
        timing: curvyo_connector_io::server::ServerTiming::default(),
        hooks: None,
    })
    .unwrap();
    let (answer, key) = run_test_unpaired("127.0.0.1", service.addr().port());
    let TestAnswer::Maintenance {
        protocol,
        version,
        fingerprint,
        closes_in_s,
        ..
    } = answer
    else {
        panic!("{answer:?}");
    };
    assert_eq!(protocol, 2);
    assert_ne!(version, "");
    // The fingerprint is the key the connector shows, and the app keeps that key for the setup.
    assert_eq!(fingerprint, service.spki().fingerprint());
    assert_eq!(key, Some(service.spki()));
    assert!(closes_in_s > 0);
}

#[test]
fn test_connection_with_garbage_says_not_a_valid_address() {
    let (_server, _dir, record) = rig();
    let answer = test_of("not an address", DEFAULT_PORT, &record);
    assert!(matches!(
        answer,
        TestAnswer::Failed {
            error: LinkError::BadAddress
        }
    ));
}

#[test]
fn test_connection_with_nothing_listening_says_nothing_answers_at_the_dialled_address() {
    let (server, _dir, record) = rig();
    let port = server.addr().port();
    drop(server);
    let answer = test_of("127.0.0.1", port, &record);
    let TestAnswer::Failed {
        error: LinkError::Unreachable { address },
    } = answer
    else {
        panic!("{answer:?}");
    };
    assert_eq!(address, format!("127.0.0.1:{port}"));
}
