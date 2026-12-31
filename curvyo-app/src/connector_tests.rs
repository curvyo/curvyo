//! Tests of the job commands.

use super::*;
use curvyo_connector_core::{JogAxis, JogDirection, JogStep, Millimetres};

#[test]
fn a_continue_call_carries_the_owners_confirmations_to_the_message() {
    let call: ListCall = serde_json::from_str(
        r#"{"kind":"continue","jobId":"00000000-0000-0000-0000-000000000001","line":28,
            "workpiece":[1.0,2.0,3.0],"references":[[4.5,6.0]],"tool":"measured"}"#,
    )
    .unwrap();
    let Message::ContinueJob {
        line,
        workpiece,
        references,
        tool,
        ..
    } = call.message()
    else {
        panic!("not a continue");
    };
    assert_eq!(line, 28);
    assert_eq!(workpiece, Some([1.0, 2.0, 3.0].map(Millimetres)));
    assert_eq!(references, [[4.5, 6.0].map(Millimetres)]);
    assert_eq!(tool, Some(ToolChoice::Measured));
    // Slice 1's call without the fields still parses.
    let plain: ListCall = serde_json::from_str(
        r#"{"kind":"continue","jobId":"00000000-0000-0000-0000-000000000001","line":3}"#,
    )
    .unwrap();
    assert!(matches!(
        plain.message(),
        Message::ContinueJob { workpiece: None, ref references, tool: None, .. } if references.is_empty()
    ));
}

#[test]
fn a_set_reference_call_becomes_the_message_and_two_confirms_pass_through() {
    let call: ListCall = serde_json::from_str(
        r#"{"kind":"setReference","jobId":"00000000-0000-0000-0000-000000000001","index":2}"#,
    )
    .unwrap();
    assert!(matches!(
        call.message(),
        Message::SetJobReference { index: 2, .. }
    ));
    let two: ListCall = serde_json::from_str(
        r#"{"kind":"continue","jobId":"00000000-0000-0000-0000-000000000001","line":3,
            "references":[[1.0,2.0],[3.0,4.0]]}"#,
    )
    .unwrap();
    assert!(matches!(
        two.message(),
        Message::ContinueJob { ref references, .. } if references.len() == 2
    ));
}

fn status(state: JobState, job_id: Option<Uuid>) -> Message {
    Message::Status {
        state,
        job: job_id.map(|job_id| curvyo_connector_core::Progress {
            job_id,
            line: 0,
            lines: 3,
            elapsed_ms: 0,
            from_line: None,
            entering: false,
        }),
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
        stopped_at: None,
        exit_after_job: false,
        wait: None,
        change: None,
        stopped_by: None,
    }
}

#[test]
fn start_takes_the_job_id_from_a_ready_status_only() {
    let id = Uuid::nil();
    assert_eq!(
        ready_job_id(&status(JobState::Ready, Some(id)), None),
        Some(id)
    );
    assert_eq!(ready_job_id(&status(JobState::Idle, None), None), None);
    assert_eq!(
        ready_job_id(&status(JobState::Running, Some(id)), None),
        None
    );
    // `specs/0128` A26: an owner's Confirm start takes the id of the start a member requested;
    // the foreground wait for Enter carries no requester and is not confirmed from the app.
    let mut waiting = status(JobState::AwaitingLocalStart, Some(id));
    assert_eq!(ready_job_id(&waiting, None), None);
    if let Message::Status { requested_by, .. } = &mut waiting {
        *requested_by = Some("Phone".into());
    }
    assert_eq!(ready_job_id(&waiting, None), Some(id));
}

#[test]
fn jog_maps_to_one_step_message_and_needs_its_request() {
    let request = JogRequest {
        axis: JogAxis::Y,
        direction: JogDirection::Minus,
        step: Some(JogStep::Tenth),
        distance: None,
        feed: None,
    };
    let idle = status(JobState::Idle, None);
    assert_eq!(
        command_message("jog", &idle, None, Some(request), None),
        Some(Message::Jog {
            axis: JogAxis::Y,
            direction: JogDirection::Minus,
            step: JogStep::Tenth,
            hold: false,
        })
    );
    assert_eq!(command_message("jog", &idle, None, None, None), None);
    // The request's words are the wire's: closed sets, never a number.
    let parsed: JogRequest =
        serde_json::from_str(r#"{"axis":"X","direction":"Plus","step":"0.1"}"#).unwrap();
    assert_eq!(parsed.step, Some(JogStep::Tenth));
    assert!(
        serde_json::from_str::<JogRequest>(r#"{"axis":"X","direction":"Plus","step":"7"}"#)
            .is_err()
    );
}

#[test]
fn c97_zero_xy_and_zero_z_map_to_set_zero_and_a_z_jog_reads_its_words() {
    let idle = status(JobState::Idle, None);
    assert_eq!(
        command_message("zero_xy", &idle, None, None, None),
        Some(Message::SetZero {
            axes: curvyo_connector_core::ZeroAxes::Xy
        })
    );
    assert_eq!(
        command_message("zero_z", &idle, None, None, None),
        Some(Message::SetZero {
            axes: curvyo_connector_core::ZeroAxes::Z
        })
    );
    let parsed: JogRequest =
        serde_json::from_str(r#"{"axis":"Z","direction":"Minus","step":"0.01"}"#).unwrap();
    assert_eq!(
        (parsed.axis, parsed.step),
        (JogAxis::Z, Some(JogStep::Hundredth))
    );
}

#[test]
fn home_maps_to_the_home_message_in_any_state_and_unknown_words_to_none() {
    for state in [
        JobState::Idle,
        JobState::Ready,
        JobState::Alarm,
        JobState::Running,
    ] {
        assert_eq!(
            command_message("home", &status(state, None), None, None, None),
            Some(Message::Home)
        );
    }
    let id = Uuid::nil();
    assert_eq!(
        command_message(
            "start",
            &status(JobState::Ready, Some(id)),
            None,
            None,
            None
        ),
        Some(Message::Start { job_id: id })
    );
    assert_eq!(
        command_message("start", &status(JobState::Idle, None), None, None, None),
        None
    );
    assert_eq!(
        command_message("reboot", &status(JobState::Idle, None), None, None, None),
        None
    );
}
