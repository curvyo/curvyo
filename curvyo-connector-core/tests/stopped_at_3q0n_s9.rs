//! `specs/3q0n` slice 9, S9-C19 (wire part): the status carries where a tool change ended, and
//! an older connector's status without it still reads.
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::change_guide::{Row, StopRecord};
use curvyo_connector_core::{Message, State, decode, encode};

fn status(stopped_at: Option<StopRecord>) -> Message {
    Message::Status {
        state: State::Idle,
        job: None,
        position: None,
        alarm: None,
        detail: None,
        pause_pending: false,
        requested_by: None,
        job_name: None,
        sent_by: None,
        homed: false,
        machine_position: None,
        work_offset: None,
        frame_id: None,
        target: None,
        tool_change: None,
        addon_failure: None,
        hook_armed: false,
        change: None,
        stopped_at: stopped_at.map(Box::new),
        exit_after_job: false,
        stopped_by: None,
        wait: None,
    }
}

#[test]
fn s9_c19_the_stop_record_travels_in_the_status_and_none_adds_no_key() {
    let stop = StopRecord {
        tool: 2,
        change: 1,
        row: Some(Row::ToolOutOfHolder),
        mpos: Some([-100.0, -20.0, -30.0]),
    };
    let text = encode(&status(Some(stop.clone()))).unwrap();
    assert!(text.contains("\"stopped_at\""), "{text}");
    assert_eq!(decode(&text).unwrap(), status(Some(stop)));
    // Nothing changes for a status without it: the older goldens stay byte-identical.
    assert!(!encode(&status(None)).unwrap().contains("stopped_at"));
}

#[test]
fn s9_c19_a_status_of_an_older_connector_without_the_key_reads_as_none() {
    let older = encode(&status(None)).unwrap();
    assert_eq!(decode(&older).unwrap(), status(None));
}
