//! S2-C6 to S2-C8 (`specs/3q0n`, ADR xw54) through the session: the peer address and the
//! client kind of `Hello` decide who lifts a lock. The peer is injected, as in `gate_tests.rs`.

use std::net::{IpAddr, TcpListener};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use curvyo_connector_core::{ClientKind, ErrorCode, Message, SettingKey};

use crate::client::{CONNECT_TIMEOUT, Connection, connect_as, open_paired_as};
use crate::connector::Connector;
use crate::hub::{ControllerChoice, HubSettings};
use crate::pin_verifier::PinMode;
use crate::server_tls::server_config;

const WAIT: Duration = Duration::from_secs(20);

/// A foreground hub served on the loopback as if every connection came from `peer`; a paired
/// connection of each kind.
fn rig(peer: IpAddr) -> (Connection, Connection, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let identity = crate::identity::load_or_create(dir.path()).unwrap();
    let tls = server_config(&identity).unwrap();
    let (connector, _notices) = Connector::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::None,
            require_local_start: false,
            connector_name: "workshop-pi".into(),
            spki: identity.spki,
        },
        Instant::now(),
    );
    let connector = Arc::new(connector);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let served = Arc::clone(&connector);
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let (tls, connector) = (Arc::clone(&tls), Arc::clone(&served));
            std::thread::spawn(move || {
                crate::session::serve(stream, peer, &tls, connector, &AtomicBool::new(false));
            });
        }
    });
    let pair = |kind: ClientKind, name: &str| {
        let code = connector.issue_code(Instant::now()).unwrap();
        let record = connect_as(kind, &address, PinMode::Capture, CONNECT_TIMEOUT)
            .unwrap()
            .pair(&code, name, Instant::now() + WAIT)
            .unwrap();
        open_paired_as(kind, &address, record.spki, &record.token, CONNECT_TIMEOUT)
            .unwrap()
            .0
    };
    let app = pair(ClientKind::App, "Laptop");
    let ctl = pair(ClientKind::Ctl, "curvyoctl@test");
    (app, ctl, dir)
}

fn ask(c: &mut Connection, message: &Message) -> Message {
    c.request(message, Instant::now() + WAIT).unwrap()
}

fn lock_110() -> Message {
    Message::LockSettings {
        keys: vec![SettingKey::of(110)],
        all: false,
    }
}

fn unlock_110() -> Message {
    Message::UnlockSettings {
        keys: vec![SettingKey::of(110)],
        all: false,
    }
}

fn error_code(answer: &Message) -> Option<ErrorCode> {
    match answer {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    }
}

/// S2-C6: from a peer that is neither loopback nor the host's own address, `curvyoctl` may lock but
/// not lift (`unlock` and `unlock --all`); the lock stays.
#[test]
fn s2_c06_a_remote_curvyoctl_may_lock_but_not_unlock() {
    let (_, mut ctl, _dir) = rig("192.0.2.7".parse().unwrap());
    assert!(matches!(
        ask(&mut ctl, &lock_110()),
        Message::SettingsLocks { .. }
    ));
    for message in [
        unlock_110(),
        Message::UnlockSettings {
            keys: Vec::new(),
            all: true,
        },
    ] {
        assert_eq!(
            error_code(&ask(&mut ctl, &message)),
            Some(ErrorCode::UnlockLocalOnly)
        );
    }
    let Message::SettingsLocks { locks, .. } = ask(&mut ctl, &Message::GetSettingsLocks) else {
        panic!("no locks");
    };
    assert_eq!(locks.len(), 1);
}

/// S2-C7: the same lift from the loopback by `curvyoctl` works.
#[test]
fn s2_c07_the_same_unlock_from_the_loopback_works() {
    let (_, mut ctl, _dir) = rig("127.0.0.1".parse().unwrap());
    ask(&mut ctl, &lock_110());
    let Message::SettingsLocks { locks, .. } = ask(&mut ctl, &unlock_110()) else {
        panic!("not lifted");
    };
    assert!(locks.is_empty());
}

/// S2-C8: the app's `Hello` makes both calls `LockedAtConnector`, from the loopback or not.
#[test]
fn s2_c08_an_app_on_the_loopback_is_refused_too() {
    for peer in ["127.0.0.1", "192.0.2.7"] {
        let (mut app, mut ctl, _dir) = rig(peer.parse().unwrap());
        ask(&mut ctl, &lock_110());
        for message in [lock_110(), unlock_110()] {
            assert_eq!(
                error_code(&ask(&mut app, &message)),
                Some(ErrorCode::LockedAtConnector),
                "{peer}"
            );
        }
        let Message::SettingsLocks { locks, .. } = ask(&mut ctl, &Message::GetSettingsLocks) else {
            panic!("no locks");
        };
        assert_eq!(locks.len(), 1, "nothing changed");
    }
}
