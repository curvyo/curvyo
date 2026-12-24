//! `specs/yccg-cloud` criteria 89 and 90 (plan D2c.1, D2c.6): `curvyoctl` without a cloud shows
//! no cloud rows, `cloud` says the connector is in none, and `enrol` refuses a plain address
//! before anything is sent and names an unreachable cloud in 22.12's words.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{computer, connector};
use curvyo_connector_io::cloud::NOT_ENCRYPTED_TEXT;

#[test]
fn without_a_cloud_status_has_no_cloud_rows_and_enrol_refuses_plain_and_unreachable() {
    let c = connector();
    let mut marc = computer("marc-laptop");
    marc.setup(&c);
    let status = marc.ok(&["status"]);
    assert!(!status.contains("Cloud:"), "{status}");
    assert!(!status.contains("Owner:"), "{status}");
    assert_eq!(marc.ok(&["cloud"]), "workshop-laser is in no cloud\n");
    let plain = marc.run(&["enrol", "--cloud", "ws://192.168.1.20:8787"]);
    assert_eq!(plain.code, 2, "{plain:?}");
    assert!(plain.err.contains(NOT_ENCRYPTED_TEXT), "{plain:?}");
    assert_eq!(plain.out, "");
    let gone = marc.run(&["enrol", "--cloud", "ws://127.0.0.1:1"]);
    assert_eq!(gone.code, 1, "{gone:?}");
    assert_eq!(
        gone.out, "Enrolling workshop-laser in 127.0.0.1:1\n",
        "{gone:?}"
    );
    assert_eq!(
        gone.err,
        "curvyoctl: Lost the connection to 127.0.0.1:1. Nothing was enrolled.\n"
    );
    let usage = marc.run(&["enrol"]);
    assert_eq!(usage.code, 2);
    assert!(
        usage.err.contains("enrol needs --cloud <address>"),
        "{usage:?}"
    );
}
