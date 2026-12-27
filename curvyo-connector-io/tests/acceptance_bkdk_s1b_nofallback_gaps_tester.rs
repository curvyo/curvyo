//! Tester's gap test of S1b-C36 over the wire (Frage r4q1): a connector that announces canonical
//! version 1 only (the connection's greeting says so) is sent a version-2 job. The client refuses
//! it by name on line 1 and no byte reaches the machine or the connector; a version-1 job on the
//! same connection is still taken. Seam: the real connector always announces `[1, 2]`
//! (`CANONICAL_VERSIONS` is a constant), so the older connector is the greeting the client holds,
//! as the client of an old connector would hold it.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Instant;

use common::WAIT;
use common::virtual_pty::connected_with_settings;
use curvyo_connector_core::Formats;
use curvyo_connector_io::job_send::{ConfigWrite, SendError};
use serde_json::Value;

const RAISED: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/change_raised.ngc");
const RAISED_CONFIG: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/change_raised.config.json");
const HOMES: [(u16, &str); 1] = [(22, "1")];

#[test]
fn s1b_c36_an_older_connector_refuses_a_version_two_job_on_line_1_and_holds_no_byte() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        let config: Value = serde_json::from_str(RAISED_CONFIG).unwrap();
        assert!(matches!(
            c.machine_config_call(config, None).unwrap(),
            ConfigWrite::Stored(_)
        ));
        let announced = c.greeting.formats.clone().expect("the connector announces");
        assert_eq!(
            announced.canonical,
            [1, 2],
            "the real connector reads 1 and 2"
        );
        let wire_before = pty.received.lock().unwrap().len();
        c.greeting.formats = Some(Formats {
            version: announced.version.clone(),
            canonical: vec![1],
            config: Vec::new(),
        });
        let got = c.send_file_text("raised.ngc", RAISED, Instant::now() + WAIT);
        match got {
            Err(SendError::RejectedSaying(_, words)) => {
                assert_eq!(words, "Line 1: canonical 2 needs a newer connector");
            }
            other => panic!("expected the refusal, got {other:?}"),
        }
        assert_eq!(
            pty.received.lock().unwrap().len(),
            wire_before,
            "no byte reached the machine"
        );
        // the same connection still takes a version-1 job: the refusal is the version's
        let one = RAISED
            .replace("(curvyo change_safe_z -3)\n", "")
            .replace("canonical 2", "canonical 1");
        let taken = c.send_file_text("plain.ngc", &one, Instant::now() + WAIT);
        assert!(taken.is_ok(), "a canonical 1 job is taken: {taken:?}");
    });
}
