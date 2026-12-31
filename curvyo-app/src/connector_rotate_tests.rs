//! `specs/yccg-cloud` criterion 80 (ux-notes 22.9) for the app's side on the local network,
//! against an in-process connector set up by its owner: the stored pairing follows the new key
//! and token, another app must pair again, and a member is refused in the connector's words.

use std::cell::RefCell;
use std::time::Instant;

use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, LogLevel, Message, Role,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, connect, open_paired};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};

use super::*;
use crate::connector_dial::test_links::logged_in;

fn deadline() -> Instant {
    Instant::now() + CONNECT_TIMEOUT
}

/// A connector configured by its owner; the owner's pairing record.
fn configured() -> (RunningServer, tempfile::TempDir, PairingRecord) {
    let dir = tempfile::tempdir().unwrap();
    let server = RunningServer::start_service(&ServiceConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: dir.path().to_owned(),
        host_name: "workshop-pi".into(),
        timing: ServerTiming::default(),
        hooks: None,
    })
    .unwrap();
    let mut setup = connect(
        &server.addr().to_string(),
        PinMode::Capture,
        CONNECT_TIMEOUT,
    )
    .unwrap();
    let answer = setup
        .request(
            &Message::ApplyConfig {
                config: ConnectorConfig {
                    machines: vec![ConnectorMachine {
                        id: None,
                        name: "Laser PC".into(),
                        require_home: false,
                        fixed: false,
                        controller: ControllerConfig::Fake {
                            lines_per_second: 20,
                            alarm_at_line: None,
                            spindle: false,
                        },
                        addons: Vec::new(),
                        locks: std::collections::BTreeMap::new(),
                        inputs: Vec::new(),
                    }],
                    format: 1,
                    name: "Laser PC".into(),
                    owner: Some("Marc".into()),
                    listen: None,
                    log_level: LogLevel::Info,
                    advertise: false,
                },
                client_name: "Laptop".into(),
            },
            deadline(),
        )
        .unwrap();
    let Message::ConfigApplied {
        token: Some(token), ..
    } = answer
    else {
        panic!("{answer:?}");
    };
    let record = PairingRecord {
        spki: server.spki(),
        token: Token::from_hex(token.expose()).unwrap(),
        connector_name: "Laser PC".into(),
    };
    (server, dir, record)
}

/// A second app paired with `role` by a code the owner issued.
fn pair(server: &RunningServer, owner: &PairingRecord, name: &str, role: Role) -> PairingRecord {
    let address = server.addr().to_string();
    let (mut connection, _) =
        open_paired(&address, owner.spki, &owner.token, CONNECT_TIMEOUT).unwrap();
    let answer = connection
        .request(
            &Message::IssueCode {
                client_name: name.into(),
                role,
            },
            deadline(),
        )
        .unwrap();
    let Message::CodeIssued { code, .. } = answer else {
        panic!("{answer:?}");
    };
    connect(&address, PinMode::Expect(owner.spki), CONNECT_TIMEOUT)
        .unwrap()
        .pair(code.expose(), name, deadline())
        .unwrap()
}

#[test]
fn d3_80_rotate_on_the_lan_keeps_the_new_pairing_and_names_who_must_pair_again() {
    let (server, _dir, record) = configured();
    let tablet = pair(&server, &record, "Workshop PC", Role::Member);
    let kept = RefCell::new(None::<PairingRecord>);
    let keep = |r: &PairingRecord| {
        *kept.borrow_mut() = Some(PairingRecord::from_bytes(&r.to_bytes()).unwrap());
    };
    let answer = rotate_record(
        logged_in(&server.addr().to_string(), 0, &record, &keep),
        &keep,
    );
    let new_spki = server.spki();
    assert_ne!(new_spki, record.spki, "a new key");
    assert_eq!(
        answer,
        RotateAnswer::Rotated {
            fingerprint: new_spki.fingerprint(),
            unpaired: vec!["Workshop PC".to_owned()],
        }
    );
    let stored = kept.borrow_mut().take().expect("the new pairing was kept");
    assert_eq!(stored.spki, new_spki, "the stored pin follows the new key");
    assert_eq!(stored.connector_name, "Laser PC");
    let address = server.addr().to_string();
    assert!(
        open_paired(&address, stored.spki, &stored.token, CONNECT_TIMEOUT).is_ok(),
        "the kept token logs in under the new key"
    );
    assert!(matches!(
        open_paired(&address, new_spki, &tablet.token, CONNECT_TIMEOUT),
        Err(ClientError::NoLongerPaired)
    ));
}

#[test]
fn d3_80_a_member_is_refused_in_the_connectors_words_and_nothing_is_kept() {
    let (server, _dir, record) = configured();
    let member = pair(&server, &record, "Workshop PC", Role::Member);
    let kept = RefCell::new(0);
    let keep = |_: &PairingRecord| *kept.borrow_mut() += 1;
    let answer = rotate_record(
        logged_in(&server.addr().to_string(), 0, &member, &keep),
        &keep,
    );
    assert_eq!(
        answer,
        RotateAnswer::Refused {
            cause: "Only an owner may send this".to_owned()
        }
    );
    assert_eq!(*kept.borrow(), 0);
    assert_eq!(server.spki(), record.spki, "the key stays");
}
