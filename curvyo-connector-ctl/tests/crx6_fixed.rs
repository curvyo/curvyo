//! `specs/crx6` slice 2, criterion 13 at `curvyoctl`: `fixed on|off` sets and lifts the mark on the
//! connector's own computer (these tests run on loopback), and a fixed connector refuses a change
//! of its name from `apply-config`. Refusals by origin are tested at the hub (`crx6_fixed` of
//! `curvyo-connector-io`).
#![allow(clippy::unwrap_used)]

mod common;

use common::{computer, connector};

#[test]
fn crx6_13_fixed_on_and_off_set_and_lift_the_mark() {
    let connector = connector();
    let mut marc = computer("marc-laptop");
    marc.setup(&connector);
    assert!(!marc.ok(&["get-config"]).contains("fixed"));
    assert_eq!(
        marc.ok(&["fixed", "on"]),
        "workshop-laser is fixed to this machine.\n"
    );
    let config = marc.ok(&["get-config"]);
    assert!(
        config.contains("fixed = true") && config.contains("format = 10"),
        "{config}"
    );
    assert_eq!(
        marc.ok(&["fixed", "on"]),
        "workshop-laser is fixed already.\n"
    );
    let audit = marc.ok(&["audit"]);
    assert!(
        audit.contains("config-changed") || audit.contains("changed"),
        "{audit}"
    );
    assert_eq!(
        marc.ok(&["fixed", "off"]),
        "workshop-laser is no longer fixed.\n"
    );
    let lifted = marc.ok(&["get-config"]);
    assert!(
        !lifted.contains("fixed") && lifted.contains("format = 10"),
        "{lifted}"
    );
    assert_eq!(marc.run(&["fixed"]).code, 2);
    assert_eq!(marc.run(&["fixed", "maybe"]).code, 2);
}

#[test]
fn crx6_11_a_fixed_connector_refuses_a_new_name_from_apply_config() {
    let connector = connector();
    let mut marc = computer("marc-laptop");
    marc.setup(&connector);
    marc.ok(&["fixed", "on"]);
    let text = std::fs::read_to_string(&marc.config)
        .unwrap()
        .replace("workshop-laser", "other-name")
        .replace("format = 1", "format = 10\nfixed = true");
    std::fs::write(&marc.config, text).unwrap();
    let file = marc.config.display().to_string();
    let ran = marc.run(&["apply-config", "-f", &file]);
    assert_eq!(ran.code, 1, "{ran:?}");
    assert!(
        ran.err
            .contains("name: fixed to this machine at the connector"),
        "{ran:?}"
    );
}
