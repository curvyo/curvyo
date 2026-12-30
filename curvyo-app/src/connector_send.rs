//! Send to machine (`specs/0125-send-to-machine`; architect addendum B4, B5, B7): the job bytes of a
//! laser page reach the connector as the raw body of one command, and the send is followed by its
//! job id until the connector has accepted or lost it, also across a dropped connection. The
//! webview never gets the token; it gets the job id, counts and the resolution. A press that asked
//! for it also starts the job it sent (`specs/0134`, `connector_start`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use curvyo_connector_core::change_guide::ChangePlan;
use curvyo_connector_core::{
    Dialect, JobKind, JobMap, JobMode, JobShape, JobTool, Message, RejectReason, Resolution,
    SendWatch,
};
use curvyo_connector_io::client::DEFAULT_PORT;
use curvyo_connector_io::job_send::new_job_id;
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::send_tracked::{
    SendEnd, SharedWatch, observe_shared, send_tracked_measured, watched_job,
};
use serde::{Deserialize, Serialize};
use tauri::ipc::Request;
use tauri::{AppHandle, Emitter, State};

use crate::connector::{ConnectorState, load_record};
use crate::connector_link::{LinkError, reject_name};
use crate::connector_plan::{refusal_of, submit_map, submit_plan};
use crate::connector_start::{StartView, start_own_job, starts_after_send};
use crate::device_keys::OpenStore;
use crate::raw_ipc::call_args;

/// The longest a job transfer may take.
const SEND_TIMEOUT: Duration = Duration::from_secs(120);

/// A send that has not been answered yet: its watch and the counts the page shows.
pub(crate) struct Pending {
    watch: SharedWatch,
}

/// The sends in flight, by machine profile id.
pub(crate) type PendingSends = Mutex<HashMap<String, Arc<Pending>>>;

/// How the connector stands to a sent job, as the page reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ResolutionView {
    /// The connector holds the job.
    Accepted,
    /// The connector refused it, with the name of the reason.
    Rejected { reason: String },
    /// The connector refused it and said why (`specs/bkdk` S1-C28): the page reads `rejected` with
    /// the `text` and shows it as sent.
    #[serde(rename = "rejected")]
    RejectedSaying { reason: String, text: String },
    /// The connector shows no such job after the transfer.
    NotReceived,
}

impl From<Resolution> for ResolutionView {
    fn from(resolution: Resolution) -> Self {
        match resolution {
            Resolution::Accepted => Self::Accepted,
            Resolution::Rejected(reason) => Self::Rejected {
                reason: reject_name(reason),
            },
            Resolution::RejectedSaying(reason, text) => Self::RejectedSaying {
                reason: reject_name(reason),
                text,
            },
            Resolution::NotReceived => Self::NotReceived,
        }
    }
}

/// The answer of `connector_send_page_job`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum PageSendAnswer {
    /// This call got the answer.
    Resolved {
        job_id: String,
        resolution: ResolutionView,
        /// What the start step did, when the press asked for it and the job was accepted on a
        /// free machine (`0134` SS1).
        #[serde(skip_serializing_if = "Option::is_none")]
        start: Option<StartView>,
    },
    /// The watcher got the answer first; its `sendResolved` event carries it. The start step
    /// still ran when this call saw `JobAccepted` itself.
    ResolvedElsewhere {
        #[serde(skip_serializing_if = "Option::is_none")]
        start: Option<StartView>,
    },
    /// The connection dropped and could not be re-read; the watcher resolves the send later.
    Unresolved { error: LinkError },
    /// Nothing was sent.
    Failed { error: LinkError },
}

/// What the page is told besides the watcher's statuses.
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum SendEvent {
    /// A send began: its id, to match the resolution, and its counts.
    SendStarted {
        job_id: String,
        lines: u32,
        bytes: u64,
    },
    /// The send ended; emitted by the watcher when it got the answer.
    SendResolved {
        job_id: String,
        resolution: ResolutionView,
    },
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SendPayload {
    profile_id: String,
    #[serde(flatten)]
    event: SendEvent,
}

fn emit(app: &AppHandle, profile_id: &str, event: SendEvent) {
    let _ = app.emit(
        crate::CONNECTOR_EVENT,
        SendPayload {
            profile_id: profile_id.to_owned(),
            event,
        },
    );
}

/// Whether a send of `profile_id` still awaits its answer: the watcher keeps trying meanwhile.
pub(crate) fn send_pending(pending: &PendingSends, profile_id: &str) -> bool {
    pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(profile_id)
        .is_some_and(|held| watched_job(&held.watch).is_some())
}

/// The watcher saw `status`: if it settles the send of `profile_id`, the event to tell the page.
pub(crate) fn resolve_by_status(
    pending: &PendingSends,
    profile_id: &str,
    status: &Message,
) -> Option<(String, ResolutionView)> {
    let held = pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(profile_id)
        .cloned()?;
    let job_id = watched_job(&held.watch)?;
    let resolution = observe_shared(&held.watch, status)?;
    Some((job_id.to_string(), resolution.into()))
}

/// Tells the page what the watcher's `status` settled, if anything.
pub(crate) fn report_resolution(
    app: &AppHandle,
    pending: &PendingSends,
    profile_id: &str,
    status: &Message,
) {
    if let Some((job_id, resolution)) = resolve_by_status(pending, profile_id, status) {
        emit(
            app,
            profile_id,
            SendEvent::SendResolved { job_id, resolution },
        );
    }
}

/// The send itself, without a window: opens fresh connections to `address`, sends `text` and
/// follows the job of `held`. With `start`, and when the send's own first status says the machine
/// is free (`0134` UX P4), `Start` for this job id follows `JobAccepted` on the same connection.
#[cfg(test)]
fn run_send(
    address: &str,
    default_port: u16,
    record: &PairingRecord,
    held: &Pending,
    job: ((JobShape, Option<u32>), &str, &str),
    start: bool,
) -> PageSendAnswer {
    run_send_planned(
        address,
        default_port,
        (record, &|_| {}),
        held,
        job,
        (start, None, None, &[]),
    )
}

/// `run_send` with the tool-change plan of the job: it goes to the connector on the connection
/// that got `JobAccepted`, before any `Start`. An older connector that does not know it runs a
/// manual or plate change as a plain hold; a sensor change is not started.
fn run_send_planned(
    address: &str,
    default_port: u16,
    (record, keep): (&PairingRecord, crate::connector_token::Keep<'_>),
    held: &Pending,
    job: ((JobShape, Option<u32>), &str, &str),
    (start, plan, map, tools): (bool, Option<&ChangePlan>, Option<&JobMap>, &[JobTool]),
) -> PageSendAnswer {
    let (shaped, name, text) = job;
    let job_id = watched_job(&held.watch);
    let mut first: Option<Message> = None;
    let mut open = || {
        let opened = crate::connector_token::open_record(address, default_port, record, keep);
        if let Ok((_, status)) = &opened
            && first.is_none()
        {
            first = Some(status.clone());
        }
        opened
    };
    let tracked = send_tracked_measured(
        &mut open,
        &held.watch,
        (shaped.0, shaped.1, tools),
        (name, text),
        Instant::now() + SEND_TIMEOUT,
    );
    let (end, accepted_on) = match tracked {
        Err(error) => {
            return PageSendAnswer::Failed {
                error: error.into(),
            };
        }
        Ok(tracked) => tracked,
    };
    let started = match (accepted_on, job_id) {
        (Some(mut connection), Some(id)) => {
            let answer = plan.map(|p| (p, submit_plan(&mut connection, id, p)));
            if let Some(map) = map {
                submit_map(&mut connection, id, map);
            }
            match answer {
                // Without the guide a tool length sensor cannot store its offset: not started.
                Some((p, a)) if let Some(reason) = refusal_of(p, a) => {
                    Some(StartView::NotStarted { reason })
                }
                _ if starts_after_send(start, first.as_ref()) => {
                    Some(start_own_job(&mut connection, id))
                }
                _ => None,
            }
        }
        _ => None,
    };
    match end {
        SendEnd::Resolved(resolution) => PageSendAnswer::Resolved {
            job_id: job_id.map(|id| id.to_string()).unwrap_or_default(),
            resolution: resolution.into(),
            start: started,
        },
        SendEnd::ResolvedElsewhere => PageSendAnswer::ResolvedElsewhere { start: started },
        SendEnd::Unresolved(error) => PageSendAnswer::Unresolved {
            error: error.into(),
        },
    }
}

/// The arguments besides the job's bytes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SendArgs {
    profile_id: String,
    address: String,
    name: String,
    /// The press asked for a start: the name the maker saw and the page's fresh status said so
    /// (`0134` SS9, SS13).
    #[serde(default)]
    start: bool,
    /// The job's dialect as the page that built it says (`specs/0159` criterion 96).
    dialect: Dialect,
    /// A G-code job's mode; absent for the cutter dialects.
    #[serde(default)]
    mode: Option<JobMode>,
    /// A plotter job's step in µm for the connector's cut meter (`specs/zxzg` MM14); absent for
    /// the others and from an older page.
    #[serde(default)]
    step_um: Option<u32>,
    /// The tool-change plan of a CNC job with a description (`specs/3q0n` slice 7); absent for
    /// the others and from an older page.
    #[serde(default)]
    change_plan: Option<ChangePlan>,
    /// The job map of a CNC job: where its passes start (`specs/x0k2-continue-job` adrs X1);
    /// absent for the others and from an older page.
    #[serde(default)]
    job_map: Option<JobMap>,
    /// The tool table of a canonical job (`specs/bkdk` S1b-C20); absent for every other dialect
    /// and from an older page.
    #[serde(default)]
    tools: Vec<JobTool>,
}

impl SendArgs {
    /// The job's shape: the page's dialect and mode, which the connector checks.
    const fn shape(&self) -> JobShape {
        JobShape {
            kind: JobKind::Job,
            dialect: self.dialect,
            mode: self.mode,
        }
    }
}

/// Send to machine: the raw body is the job text of the page (the file Export would write).
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_send_page_job(
    app: AppHandle,
    open: State<'_, OpenStore>,
    state: State<'_, ConnectorState>,
    request: Request<'_>,
) -> PageSendAnswer {
    let (args, bytes): (SendArgs, Vec<u8>) = match call_args(&request) {
        Ok(parsed) => parsed,
        Err(detail) => {
            return PageSendAnswer::Failed {
                error: LinkError::other(&detail),
            };
        }
    };
    let record = match load_record(&app, &open, &args.profile_id, &args.address) {
        Ok(record) => record,
        Err(error) => return PageSendAnswer::Failed { error },
    };
    let Ok(text) = String::from_utf8(bytes) else {
        // A byte outside UTF-8 can only be a damaged job: the connector would refuse it too.
        return PageSendAnswer::Resolved {
            job_id: String::new(),
            resolution: ResolutionView::Rejected {
                reason: reject_name(RejectReason::NotAscii),
            },
            start: None,
        };
    };
    let Ok(job_id) = new_job_id() else {
        return PageSendAnswer::Failed {
            error: LinkError::other(&"no random bytes are available"),
        };
    };
    let held = Arc::new(Pending {
        watch: Mutex::new(Some(SendWatch::new(job_id))),
    });
    state
        .pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(args.profile_id.clone(), Arc::clone(&held));
    emit(
        &app,
        &args.profile_id,
        SendEvent::SendStarted {
            job_id: job_id.to_string(),
            // Commands, not lines: a GP-GL command ends at ETX (`specs/0159` criterion 94).
            lines: args.dialect.command_count(&text),
            bytes: text.len() as u64,
        },
    );
    let keep = crate::connector_token::keeper(&app, &open, &args.profile_id, &args.address);
    let answer = run_send_planned(
        &args.address,
        DEFAULT_PORT,
        (&record, &keep),
        &held,
        ((args.shape(), args.step_um), &args.name, &text),
        (
            args.start,
            args.change_plan.as_ref(),
            args.job_map.as_ref(),
            &args.tools,
        ),
    );
    if !matches!(answer, PageSendAnswer::Unresolved { .. }) {
        state
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&args.profile_id);
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_connector_io::client::{CONNECT_TIMEOUT, connect};
    use curvyo_connector_io::hub::{ControllerChoice, FakeSettings};
    use curvyo_connector_io::pin_verifier::PinMode;
    use curvyo_connector_io::server::{RunningServer, ServerConfig};

    /// S1b-C20: a page that sends canonical text names its tools; an older page names none.
    #[test]
    fn a_page_sends_the_tool_table_of_a_canonical_job_and_an_older_page_none() {
        let with: SendArgs = serde_json::from_str(
            r#"{"profileId":"p","address":"a","name":"n","dialect":"rs274ngc","mode":"spindle",
                "tools":[{"number":2,"name":"Flat","description":"Flat 3 mm"}]}"#,
        )
        .unwrap();
        assert_eq!(with.shape().dialect, Dialect::Rs274ngc);
        assert_eq!(with.tools.len(), 1);
        assert_eq!(with.tools[0].number, 2);
        let older: SendArgs = serde_json::from_str(
            r#"{"profileId":"p","address":"a","name":"n","dialect":"gcode","mode":"laser"}"#,
        )
        .unwrap();
        assert_eq!(older.tools.len(), 0);
    }

    const JOB: &str = "G21\nG90\nG1 X1 F100 S10\n";
    const LASER: JobShape = JobShape::laser(JobKind::Job);

    fn rig() -> (RunningServer, tempfile::TempDir, PairingRecord) {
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
        let record = connect(
            &server.addr().to_string(),
            PinMode::Capture,
            CONNECT_TIMEOUT,
        )
        .unwrap()
        .pair(
            &server.current_code().unwrap(),
            "test app",
            Instant::now() + CONNECT_TIMEOUT,
        )
        .unwrap();
        (server, dir, record)
    }

    fn pending() -> Arc<Pending> {
        Arc::new(Pending {
            watch: Mutex::new(Some(SendWatch::new(new_job_id().unwrap()))),
        })
    }

    #[test]
    fn a_send_is_accepted_and_the_answer_names_the_job() {
        let (server, _dir, record) = rig();
        let held = pending();
        let id = watched_job(&held.watch).unwrap().to_string();
        let answer = run_send(
            &server.addr().to_string(),
            DEFAULT_PORT,
            &record,
            &held,
            ((LASER, None), "page", JOB),
            false,
        );
        assert_eq!(
            answer,
            PageSendAnswer::Resolved {
                job_id: id,
                resolution: ResolutionView::Accepted,
                start: None,
            }
        );
    }

    #[test]
    fn a_second_send_is_refused_busy_with_the_reason_name() {
        let (server, _dir, record) = rig();
        let address = server.addr().to_string();
        run_send(
            &address,
            DEFAULT_PORT,
            &record,
            &pending(),
            ((LASER, None), "one", JOB),
            false,
        );
        let answer = run_send(
            &address,
            DEFAULT_PORT,
            &record,
            &pending(),
            ((LASER, None), "two", JOB),
            true,
        );
        let PageSendAnswer::Resolved {
            resolution, start, ..
        } = answer
        else {
            panic!("{answer:?}");
        };
        // `specs/0132`: it is listed behind the held job, and never started (SS2).
        assert_eq!(resolution, ResolutionView::Accepted);
        assert_eq!(start, None, "a held job is never started (SS2)");
    }

    /// `specs/0159` criterion 95: an HPGL job to a G-code connector is refused before assembly.
    #[test]
    fn a_job_of_another_dialect_is_refused_by_the_connector() {
        let (server, _dir, record) = rig();
        let hpgl = JobShape {
            kind: JobKind::Job,
            dialect: Dialect::Hpgl,
            mode: None,
        };
        let answer = run_send(
            &server.addr().to_string(),
            DEFAULT_PORT,
            &record,
            &pending(),
            ((hpgl, Some(25)), "cut", "IN;PU0,0;PD100,0;PU;\n"),
            false,
        );
        let PageSendAnswer::Resolved { resolution, .. } = answer else {
            panic!("{answer:?}");
        };
        assert_eq!(
            resolution,
            ResolutionView::Rejected {
                reason: reject_name(RejectReason::DialectMismatch)
            }
        );
    }

    #[test]
    fn nothing_listening_fails_before_anything_is_sent() {
        let (server, _dir, record) = rig();
        let port = server.addr().port();
        drop(server);
        let answer = run_send(
            "127.0.0.1",
            port,
            &record,
            &pending(),
            ((LASER, None), "page", JOB),
            true,
        );
        assert!(
            matches!(
                answer,
                PageSendAnswer::Failed {
                    error: LinkError::Unreachable { .. }
                }
            ),
            "{answer:?}"
        );
    }

    #[test]
    fn the_watcher_resolves_a_registered_send_once() {
        let held = pending();
        let id = watched_job(&held.watch).unwrap();
        let map: PendingSends = Mutex::new(HashMap::from([("p".to_owned(), Arc::clone(&held))]));
        let status = Message::Status {
            state: curvyo_connector_core::State::Ready,
            job: Some(curvyo_connector_core::Progress {
                job_id: id,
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
        };
        assert!(send_pending(&map, "p"));
        assert_eq!(
            resolve_by_status(&map, "p", &status),
            Some((id.to_string(), ResolutionView::Accepted))
        );
        assert_eq!(resolve_by_status(&map, "p", &status), None, "once");
        assert!(!send_pending(&map, "p"));
        assert_eq!(resolve_by_status(&map, "other", &status), None);
    }

    #[test]
    fn the_wire_shape_is_tagged_camel_case() {
        let json = serde_json::to_value(PageSendAnswer::Resolved {
            job_id: "x".to_owned(),
            resolution: ResolutionView::Rejected {
                reason: "Busy".to_owned(),
            },
            start: None,
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "resolved", "jobId": "x",
                "resolution": {"kind": "rejected", "reason": "Busy"}})
        );
    }

    /// `specs/bkdk` S1-C28: the connector's words travel with the refusal, under the same kind.
    #[test]
    fn a_refusal_with_words_is_rejected_with_text() {
        let json = serde_json::to_value(ResolutionView::from(Resolution::RejectedSaying(
            RejectReason::ModeMismatch,
            "LinuxCNC takes spindle jobs only for now".to_owned(),
        )))
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "rejected", "reason": "ModeMismatch",
                "text": "LinuxCNC takes spindle jobs only for now"})
        );
    }
}

#[cfg(test)]
#[path = "connector_send_start_tests.rs"]
mod start_tests;
