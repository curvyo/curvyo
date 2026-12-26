//! Tester's acceptance test of `bkdk` slice 1b step 4 in the connector core: S1b-C24, a new config
//! started from a machine-database entry takes its controller kind's default dialect key, and a
//! controller no writer takes gets none. Written from specification.md S1b-C24 and adrs.md C21
//! before the implementation's tests were read; only the signatures of `machine_db::loaded` and
//! `machine_db::default_key` were looked at.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_connector_core::machine_db::{Kind, default_key, loaded};

/// The controller word of an entry (`grbl`, `grblhal`, ...), when it has one.
fn controller_of(e: &curvyo_connector_core::machine_db::Entry) -> Option<String> {
    e.values.machine.controller.as_ref().map(|c| c.v.clone())
}

#[test]
fn s1b_c24_every_database_entry_with_a_grbl_family_controller_gets_a_default_key() {
    let mut checked = 0;
    for entry in loaded().iter().flatten() {
        let (Some(kind), Some(controller)) = (entry.kind(), controller_of(entry)) else {
            continue;
        };
        if !matches!(controller.as_str(), "grbl" | "grblhal") {
            continue;
        }
        let key = default_key(kind, &controller)
            .unwrap_or_else(|| panic!("{} ({controller}) has no default key", entry.id));
        match kind {
            Kind::Cnc => assert!(
                key.starts_with("mill-"),
                "a mill gets a mill-* key, got {key} for {}",
                entry.id
            ),
            Kind::Laser => assert!(
                key.starts_with("laser-"),
                "a laser gets a laser-* key, got {key} for {}",
                entry.id
            ),
        }
        checked += 1;
    }
    assert!(
        checked > 0,
        "the vendored database has grbl-family entries to check"
    );
}

#[test]
fn s1b_c24_a_controller_no_writer_takes_gets_no_key_and_none_is_invented() {
    for controller in ["redline", "buildbotics", "carbide-motion"] {
        assert_eq!(
            default_key(Kind::Cnc, controller),
            None,
            "{controller} has no dialect key (no key is invented)"
        );
        assert_eq!(default_key(Kind::Laser, controller), None);
    }
}

#[test]
fn s1b_c24_an_unknown_controller_word_gets_no_key() {
    assert_eq!(default_key(Kind::Cnc, ""), None);
    assert_eq!(default_key(Kind::Laser, "no-such-controller"), None);
}

#[test]
fn s1b_c24_a_key_is_the_same_for_every_call() {
    assert_eq!(
        default_key(Kind::Cnc, "grbl"),
        default_key(Kind::Cnc, "grbl")
    );
    assert!(default_key(Kind::Cnc, "grbl").is_some());
}
