//! `specs/0169` criteria 6, 13, 14, 16 (part 1): what the desktop app does to a state directory
//! under the connector's lock: the file, the owner of a fresh directory, and the lock probe.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_connector_core::{ConnectorConfig, ConnectorMachine, ControllerConfig, LogLevel, Role};
use curvyo_connector_io::clients::Clients;
use curvyo_connector_io::config_file::{self, CONFIG_FILE, ConfigFileError};
use curvyo_connector_io::local_setup::{
    LocalSetupError, is_fresh, is_held, provision_owner, update_config,
};
use curvyo_connector_io::state_dir::{self, StateDirError};
use curvyo_connector_io::token::Token;

fn fake() -> ConnectorConfig {
    ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "Workshop laser".into(),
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
        name: "Workshop laser".into(),
        owner: None,
        listen: Some("127.0.0.1:7447".into()),
        log_level: LogLevel::Info,
        advertise: true,
    }
}

#[test]
fn a_fresh_directory_gets_the_file_the_key_an_owner_and_an_admin_line() {
    let dir = tempfile::tempdir().unwrap();
    assert!(is_fresh(dir.path()));
    let made = provision_owner(dir.path(), &fake(), "marc-laptop").unwrap();

    assert_eq!(config_file::load(dir.path()).unwrap(), Some(fake()));
    assert_eq!(state_dir::fingerprint(dir.path()).unwrap(), made.spki);
    let clients = Clients::new(dir.path()).list().unwrap();
    assert_eq!(clients.len(), 1);
    assert_eq!(clients[0].name, "marc-laptop");
    assert_eq!(Role::from(clients[0].role), Role::Owner);
    assert_eq!(clients[0].token_sha256, made.token.sha256_hex());
    assert!(
        Clients::new(dir.path())
            .accepts(&made.token.to_hex())
            .unwrap(),
        "the token logs in"
    );
    let admin = std::fs::read_to_string(dir.path().join("admin.log"))
        .map(|t| curvyo_connector_core::log_chain::entries(&t))
        .unwrap();
    assert!(
        admin.ends_with("\tconfigured\tmarc-laptop\t\tlocal file\n"),
        "{admin}"
    );
    // The token itself is nowhere on disk.
    let hex = made.token.to_hex();
    for entry in std::fs::read_dir(dir.path()).unwrap().flatten() {
        if entry.path().is_file() {
            let text = String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap()).into_owned();
            assert!(!text.contains(hex.as_str()), "{:?}", entry.path());
        }
    }
    assert!(!is_fresh(dir.path()));
}

#[test]
fn a_directory_that_is_set_up_never_gets_a_new_owner() {
    let dir = tempfile::tempdir().unwrap();
    provision_owner(dir.path(), &fake(), "marc-laptop").unwrap();
    let before = std::fs::read_to_string(dir.path().join("clients.json")).unwrap();
    let again = provision_owner(dir.path(), &fake(), "other-app");
    assert!(matches!(again, Err(LocalSetupError::NotFresh)), "{again:?}");
    assert_eq!(
        before,
        std::fs::read_to_string(dir.path().join("clients.json")).unwrap()
    );
    // Paired clients alone (a foreground pairing) count as set up too.
    let other = tempfile::tempdir().unwrap();
    let token = Token::generate().unwrap();
    Clients::new(other.path())
        .add(
            "phone",
            Role::Member,
            &token.sha256_hex(),
            time::OffsetDateTime::now_utc(),
        )
        .unwrap();
    assert!(matches!(
        provision_owner(other.path(), &fake(), "app"),
        Err(LocalSetupError::NotFresh)
    ));
    assert!(!other.path().join(CONFIG_FILE).exists());
}

#[test]
fn a_held_lock_refuses_everything_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!is_held(dir.path()), "no lock file: no connector");
    let held = state_dir::lock(dir.path()).unwrap();
    assert!(is_held(dir.path()));
    let refused = provision_owner(dir.path(), &fake(), "app");
    assert!(
        matches!(
            refused,
            Err(LocalSetupError::State(StateDirError::Locked(_)))
        ),
        "{refused:?}"
    );
    let refused = update_config(dir.path(), |_| fake());
    assert!(matches!(
        refused,
        Err(LocalSetupError::State(StateDirError::Locked(_)))
    ));
    assert!(!dir.path().join(CONFIG_FILE).exists());
    assert!(!dir.path().join("clients.json").exists());
    drop(held);
    assert!(!is_held(dir.path()));
    assert!(!is_held(&dir.path().join("missing")));
}

#[test]
fn update_keeps_what_the_edit_keeps_and_a_bad_file_stays_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let first = update_config(dir.path(), |old| {
        assert!(old.is_none());
        fake()
    })
    .unwrap();
    assert_eq!(first, fake());

    // The app changes `listen`, `controller` and the new keys, and keeps name and owner.
    let mut with_owner = fake();
    with_owner.owner = Some("Marc's workshop".into());
    config_file::store(dir.path(), &with_owner).unwrap();
    let second = update_config(dir.path(), |old| {
        let mut config = old.unwrap();
        config.listen = Some("0.0.0.0:7448".into());
        config.machines[0].require_home = true;
        config.log_level = LogLevel::Debug;
        config.machines[0].controller = ControllerConfig::GrblSerial {
            port: "/dev/ttyUSB0".into(),
            baud: 250_000,
            spindle: false,
            homing_timeout_s: 300,
        };
        config
    })
    .unwrap();
    assert_eq!(second.name, "Workshop laser");
    assert_eq!(second.owner.as_deref(), Some("Marc's workshop"));
    assert_eq!(config_file::load(dir.path()).unwrap(), Some(second));

    // A file that breaks a rule is reported with the connector's words and never replaced.
    let bad = "format = 1\nname = \"a\"\n[controller]\nkind = \"grbl-serial\"\nport = \"/dev/x\"\nhoming_timeout_s = 0\n";
    std::fs::write(dir.path().join(CONFIG_FILE), bad).unwrap();
    let error = update_config(dir.path(), |_| fake()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "controller.homing_timeout_s: 0 is not from 10 to 3,600"
    );
    assert!(matches!(
        error,
        LocalSetupError::File(ConfigFileError::Invalid(_))
    ));
    assert_eq!(
        std::fs::read_to_string(dir.path().join(CONFIG_FILE)).unwrap(),
        bad
    );

    // A result that breaks a rule is not written either.
    std::fs::write(
        dir.path().join(CONFIG_FILE),
        "format = 1\nname = \"a\"\n[controller]\nkind = \"fake\"\n",
    )
    .unwrap();
    let error = update_config(dir.path(), |_| {
        let mut c = fake();
        c.listen = Some("nowhere".into());
        c
    })
    .unwrap_err();
    assert!(matches!(error, LocalSetupError::Invalid(_)), "{error:?}");
    assert!(
        !std::fs::read_to_string(dir.path().join(CONFIG_FILE))
            .unwrap()
            .contains("nowhere")
    );
}

#[test]
fn a_failed_provision_leaves_the_directory_fresh_for_the_next_try() {
    let dir = tempfile::tempdir().unwrap();
    let mut bad = fake();
    bad.listen = Some("nowhere".into());
    assert!(matches!(
        provision_owner(dir.path(), &bad, "app"),
        Err(LocalSetupError::Invalid(_))
    ));
    assert!(matches!(
        provision_owner(dir.path(), &fake(), "a\tb"),
        Err(LocalSetupError::ClientName(_))
    ));
    assert!(is_fresh(dir.path()));
    provision_owner(dir.path(), &fake(), "app").unwrap();
}
