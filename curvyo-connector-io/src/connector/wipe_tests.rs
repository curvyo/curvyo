//! The wipe after a Reset against a change of the configuration that is on its way
//! (`specs/0177` MM10).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use curvyo_connector_core::{ClientKind, ConfigEdit, ErrorCode, Message, Peer, Role, SettingKey};

use super::{Connector, locked};
use crate::config_file;
use crate::hub::{ControllerChoice, HubMode, HubSettings, Origin};

const FILE: &str = "format = 12\nname = \"Shop\"\n\n[[machines]]\nname = \"Laser\"\n\n[machines.controller]\nkind = \"fake\"\nlines_per_second = 20\n";

#[test]
fn a_wipe_waits_for_a_change_and_none_is_taken_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    std::fs::create_dir(&state).unwrap();
    std::fs::write(state.join(config_file::CONFIG_FILE), FILE).unwrap();
    let (connector, _notices) = Connector::new(
        HubSettings {
            state_dir: state.clone(),
            controller: ControllerChoice::None,
            require_local_start: false,
            connector_name: "workshop-pi".into(),
            spki: crate::identity::load_or_create(&state).unwrap().spki,
        },
        Instant::now(),
    );
    let config = config_file::load(&state).unwrap().unwrap();
    connector.set_mode(HubMode::Configured(Box::new(config)));
    let wiped = AtomicBool::new(false);
    std::thread::scope(|threads| {
        let change = locked(&connector.common.change);
        threads.spawn(|| {
            connector.wipe().unwrap();
            wiped.store(true, Ordering::Release);
        });
        // Long enough for a wipe that does not wait to be through.
        let until = Instant::now() + Duration::from_millis(500);
        while Instant::now() < until {
            assert!(!wiped.load(Ordering::Acquire), "wiped under a change");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(state.join(config_file::CONFIG_FILE).exists());
        drop(change);
    });
    assert_eq!(std::fs::read_dir(&state).unwrap().count(), 0);
    let edit = ConfigEdit::Rename {
        id: connector.config().unwrap().machines[0].id.unwrap(),
        from: "Laser".into(),
        to: "Router".into(),
    };
    let marc = Peer::new("Marc", Role::Owner);
    let late = connector.edit_config(&[edit], &marc, Origin::default());
    assert_eq!(late.unwrap_err().code, ErrorCode::WrongState);
    let ctl = Origin {
        kind: ClientKind::Ctl,
        local: true,
    };
    let keys = vec![SettingKey::of(110)];
    let late = connector.hubs()[0].lock_settings(keys, false, &marc, ctl);
    assert!(
        matches!(
            late,
            Message::Error {
                code: ErrorCode::WrongState,
                ..
            }
        ),
        "{late:?}"
    );
    assert_eq!(std::fs::read_dir(&state).unwrap().count(), 0);
}
