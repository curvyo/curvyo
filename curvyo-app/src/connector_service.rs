//! How the app changes the maintenance tasks of a connector (`specs/zxzg-machine-maintenance`):
//! one press, one fresh connection, the answer read. The tasks themselves arrive on the watcher.

use curvyo_connector_core::{IntervalCall, Message, ServiceUnit, Uuid};
use curvyo_connector_io::client::{ClientError, Connection, DEFAULT_PORT};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::connector::load_record;
use crate::connector_link::LinkError;
use crate::device_keys::OpenStore;

/// A press in the Maintenance section. The interval is in the unit's step (tenths of an hour,
/// days); every call asks for the units form of the answer (MM11).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ServiceCall {
    Add {
        name: String,
        unit: ServiceUnit,
        interval: u32,
    },
    Edit {
        task_id: Uuid,
        name: String,
        unit: ServiceUnit,
        interval: u32,
    },
    Remove {
        task_id: Uuid,
    },
    Done {
        task_id: Uuid,
    },
}

/// A Job hours interval goes as slice 1 sends it, so a connector of slice 1 still takes it; any
/// other unit names itself, which such a connector refuses instead of reading it as hours.
fn interval_call(unit: ServiceUnit, interval: u32) -> IntervalCall {
    match unit {
        ServiceUnit::JobHours => IntervalCall::Tenths(interval),
        ServiceUnit::SpindleHours
        | ServiceUnit::Days
        | ServiceUnit::CutMetres
        | ServiceUnit::Unknown => IntervalCall::Unit { unit, interval },
    }
}

impl ServiceCall {
    fn message(&self) -> Message {
        match self {
            Self::Add {
                name,
                unit,
                interval,
            } => Message::AddServiceTask {
                name: name.clone(),
                interval: interval_call(*unit, *interval),
                units: true,
            },
            Self::Edit {
                task_id,
                name,
                unit,
                interval,
            } => Message::EditServiceTask {
                task_id: *task_id,
                name: name.clone(),
                interval: interval_call(*unit, *interval),
                units: true,
            },
            Self::Remove { task_id } => Message::RemoveServiceTask {
                task_id: *task_id,
                units: true,
            },
            Self::Done { task_id } => Message::MarkServiceDone {
                task_id: *task_id,
                units: true,
            },
        }
    }
}

/// How a press ended.
#[derive(Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ServiceAnswer {
    /// The connector took it; the tasks as they are now.
    Done {
        tasks: Box<Message>,
    },
    /// Only an owner may.
    OwnerRequired,
    /// The task is gone (another client removed it): the list is read again on the watcher.
    UnknownTask,
    /// The connector refused the name, the interval or the unit (a connector of slice 1 refuses
    /// a Days task so).
    Invalid,
    /// The connector predates maintenance.
    Unsupported,
    Failed {
        error: LinkError,
    },
}

/// The answer of the connector to `call` on `connection`.
pub(crate) fn run(connection: &mut Connection, call: &ServiceCall) -> ServiceAnswer {
    match connection.service_call(&call.message()) {
        Ok(tasks) => ServiceAnswer::Done {
            tasks: Box::new(tasks),
        },
        Err(ClientError::Protocol(code)) => match code.as_str() {
            "OwnerRequired" => ServiceAnswer::OwnerRequired,
            "UnknownTask" => ServiceAnswer::UnknownTask,
            "Malformed" => ServiceAnswer::Invalid,
            "UnknownType" => ServiceAnswer::Unsupported,
            _ => ServiceAnswer::Failed {
                error: LinkError::other(&code),
            },
        },
        Err(e) => ServiceAnswer::Failed { error: e.into() },
    }
}

/// Adds, edits or removes a task, or marks it done, over a fresh connection.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_service_command(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    call: ServiceCall,
) -> ServiceAnswer {
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => return ServiceAnswer::Failed { error },
    };
    match crate::connector_token::open_record(
        &address,
        DEFAULT_PORT,
        &record,
        &crate::connector_token::keeper(&app, &open, &profile_id, &address),
    ) {
        Ok((mut connection, _status)) => run(&mut connection, &call),
        Err(e) => ServiceAnswer::Failed { error: e.into() },
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use curvyo_connector_io::client::{CONNECT_TIMEOUT, connect, open_paired_on};
    use curvyo_connector_io::hub::{ControllerChoice, FakeSettings};
    use curvyo_connector_io::pin_verifier::PinMode;
    use curvyo_connector_io::server::{RunningServer, ServerConfig};

    use super::*;

    fn connected() -> (RunningServer, tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let server = RunningServer::start(&ServerConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 20,
                alarm_at_line: None,
            }),
            require_local_start: false,
            connector_name: "Test connector".to_owned(),
            issue_code: false,
        })
        .unwrap();
        let address = server.addr().to_string();
        let record = connect(&address, PinMode::Capture, CONNECT_TIMEOUT)
            .unwrap()
            .pair(
                &server.current_code().unwrap(),
                "test app",
                Instant::now() + CONNECT_TIMEOUT,
            )
            .unwrap();
        let (connection, _) = open_paired_on(
            &address,
            DEFAULT_PORT,
            record.spki,
            &record.token,
            CONNECT_TIMEOUT,
        )
        .unwrap();
        (server, dir, connection)
    }

    fn tasks_of(answer: &ServiceAnswer) -> Vec<curvyo_connector_core::UnitEntry> {
        match answer {
            ServiceAnswer::Done { tasks } => match tasks.as_ref() {
                Message::ServiceTasks {
                    units: true,
                    unit_tasks,
                    ..
                } => unit_tasks.clone(),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn add_done_and_remove_reach_the_connector_and_answer_with_its_tasks() {
        let (_server, _dir, mut connection) = connected();
        let added = run(
            &mut connection,
            &ServiceCall::Add {
                name: "Clean lens".into(),
                unit: ServiceUnit::JobHours,
                interval: 100,
            },
        );
        let id = tasks_of(&added)[0].task_id;
        let days = run(
            &mut connection,
            &ServiceCall::Add {
                name: "Check the exhaust".into(),
                unit: ServiceUnit::Days,
                interval: 30,
            },
        );
        assert_eq!(tasks_of(&days)[1].unit, ServiceUnit::Days);
        let done = run(&mut connection, &ServiceCall::Done { task_id: id });
        assert_eq!(tasks_of(&done)[0].counted, 0);
        let gone = run(&mut connection, &ServiceCall::Remove { task_id: id });
        assert_eq!(tasks_of(&gone).len(), 1);
    }

    #[test]
    fn a_refused_press_is_told_apart_from_a_lost_connection() {
        let (_server, _dir, mut connection) = connected();
        let missing = ServiceCall::Done {
            task_id: Uuid::from_u128(4),
        };
        assert_eq!(run(&mut connection, &missing), ServiceAnswer::UnknownTask);
        let empty = ServiceCall::Add {
            name: String::new(),
            unit: ServiceUnit::JobHours,
            interval: 100,
        };
        assert_eq!(run(&mut connection, &empty), ServiceAnswer::Invalid);
    }

    #[test]
    fn ac27_job_hours_go_as_slice_1_sends_them_and_days_name_their_unit() {
        let id = Uuid::from_u128(1);
        let edit = |unit| ServiceCall::Edit {
            task_id: id,
            name: "x".into(),
            unit,
            interval: 5,
        };
        assert_eq!(
            edit(ServiceUnit::JobHours).message(),
            Message::EditServiceTask {
                task_id: id,
                name: "x".into(),
                interval: IntervalCall::Tenths(5),
                units: true,
            }
        );
        assert_eq!(
            edit(ServiceUnit::Days).message(),
            Message::EditServiceTask {
                task_id: id,
                name: "x".into(),
                interval: IntervalCall::Unit {
                    unit: ServiceUnit::Days,
                    interval: 5
                },
                units: true,
            }
        );
        let press: ServiceCall =
            serde_json::from_str(r#"{"kind":"add","name":"x","unit":"days","interval":30}"#)
                .unwrap();
        assert!(matches!(
            press,
            ServiceCall::Add {
                unit: ServiceUnit::Days,
                ..
            }
        ));
    }
}
