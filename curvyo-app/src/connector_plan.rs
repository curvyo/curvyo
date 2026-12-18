//! The tool-change plan of a sent job (`specs/3q0n` slice 7, ADR bnmk decision 2): `SubmitChangePlan`
//! on the connection that got `JobAccepted`, after the job is `Ready` and before any `Start`.

use std::time::{Duration, Instant};

use curvyo_connector_core::change_guide::{ChangePlan, MeasureKind};
use curvyo_connector_core::{ErrorCode, JobMap, Message};
use curvyo_connector_io::Uuid;
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::frames::Frame;

/// How long the connector gets to answer the plan; it answers at once.
const PLAN_WAIT: Duration = Duration::from_secs(2);

/// What the connector did with the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlanAnswer {
    /// The connector holds the plan: it runs the guide.
    Taken,
    /// An older connector does not know `SubmitChangePlan` (`UnknownType`): A, B and D run as
    /// plain holds, C is not started.
    Older,
    /// The connector refused the plan for another reason (the code's name), or the link dropped.
    Refused(ErrorCode),
}

/// Whether running `plan` needs the connector's guide: a sensor change cannot hold its offset in a
/// plain hold (ADR 5r7c decision 7).
pub(crate) fn needs_guide(plan: &ChangePlan) -> bool {
    plan.changes
        .iter()
        .any(|c| matches!(c.measure.map(|m| m.kind), Some(MeasureKind::Sensor)))
}

/// Sends `plan` for `job_id` on `connection` and reads the answer: a status is "taken", an
/// `Error` its refusal.
pub(crate) fn submit_plan(
    connection: &mut Connection,
    job_id: Uuid,
    plan: &ChangePlan,
) -> PlanAnswer {
    let message = Message::SubmitChangePlan {
        job_id,
        plan: plan.clone(),
    };
    send_and_read(connection, &message)
}

/// Sends `map` for `job_id` on `connection` (`specs/x0k2-continue-job` adrs X1): the connector
/// takes it or not, and a job without it only loses Earlier, so the answer is not acted on.
pub(crate) fn submit_map(connection: &mut Connection, job_id: Uuid, map: &JobMap) {
    let message = Message::SubmitJobMap {
        job_id,
        map: map.clone(),
    };
    let _answer = send_and_read(connection, &message);
}

/// Sends `message` and reads the answer to it.
fn send_and_read(connection: &mut Connection, message: &Message) -> PlanAnswer {
    if connection.send(message).is_err() {
        return PlanAnswer::Refused(ErrorCode::WrongState);
    }
    let until = Instant::now() + PLAN_WAIT;
    loop {
        match connection.try_recv(until) {
            Ok(Some(Frame::Core(message))) => {
                if let Some(answer) = answer_of(&message) {
                    return answer;
                }
            }
            Ok(None) => return PlanAnswer::Taken,
            Ok(Some(_)) => {}
            Err(_) => return PlanAnswer::Refused(ErrorCode::WrongState),
        }
    }
}

/// What a connector's message says about the plan, `None` for a message that is not an answer.
fn answer_of(message: &Message) -> Option<PlanAnswer> {
    match message {
        Message::Error {
            code: ErrorCode::UnknownType,
            ..
        } => Some(PlanAnswer::Older),
        Message::Error { code, .. } => Some(PlanAnswer::Refused(*code)),
        Message::Status { .. } => Some(PlanAnswer::Taken),
        _ => None,
    }
}

/// What the send does after the connector's answer: the start refused with its reason, or `None`
/// when the send goes on (S7-C26): an older connector runs A, B and D as plain holds, and a
/// sensor change is not started because a plain hold cannot store its offset.
pub(crate) fn refusal_of(plan: &ChangePlan, answer: PlanAnswer) -> Option<String> {
    match answer {
        PlanAnswer::Older if needs_guide(plan) => Some("TooOld".to_owned()),
        PlanAnswer::Older | PlanAnswer::Taken => None,
        PlanAnswer::Refused(code) => Some(format!("{code:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_connector_core::Millimetres;
    use curvyo_connector_core::change_guide::{MeasurePlan, PlannedChange, PlannedHold, Row};

    fn plan(kind: Option<MeasureKind>) -> ChangePlan {
        ChangePlan {
            safe_z: Millimetres(-5.0),
            changes: vec![PlannedChange {
                tool: 2,
                reference: false,
                change_at: None,
                holds: vec![PlannedHold {
                    line: 7,
                    rows: vec![Row::Stopped, Row::Release],
                }],
                measure: kind.map(|kind| MeasurePlan {
                    first: 5,
                    last: 6,
                    kind,
                }),
            }],
        }
    }

    /// What a connector that does not know `SubmitChangePlan` answers to it.
    fn older() -> Message {
        Message::Error {
            code: ErrorCode::UnknownType,
            message: "Unknown message type.".to_owned(),
        }
    }

    #[test]
    fn s7_c26_an_older_connector_runs_a_b_and_d_as_plain_holds_and_c_is_not_started() {
        let answer = answer_of(&older()).unwrap();
        assert_eq!(answer, PlanAnswer::Older);
        assert_eq!(refusal_of(&plan(None), answer), None);
        let plate = MeasureKind::Plate {
            thickness_mm: Millimetres(10.0),
        };
        assert_eq!(refusal_of(&plan(Some(plate)), answer), None);
        let on_stock = MeasureKind::OnStock {
            thickness_mm: Millimetres(10.0),
        };
        assert_eq!(refusal_of(&plan(Some(on_stock)), answer), None);
        // The app's words for the reason are the frontend's (`sendText.ts`, tested there).
        assert_eq!(
            refusal_of(&plan(Some(MeasureKind::Sensor)), answer).as_deref(),
            Some("TooOld")
        );
    }

    #[test]
    fn s7_c26_a_connector_that_holds_the_plan_or_refuses_it_is_told_apart() {
        assert_eq!(
            answer_of(&Message::Error {
                code: ErrorCode::Malformed,
                message: String::new()
            }),
            Some(PlanAnswer::Refused(ErrorCode::Malformed))
        );
        assert_eq!(
            refusal_of(&plan(None), PlanAnswer::Refused(ErrorCode::Malformed)).as_deref(),
            Some("Malformed")
        );
        assert_eq!(refusal_of(&plan(None), PlanAnswer::Taken), None);
    }
}
