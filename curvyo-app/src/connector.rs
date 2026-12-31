//! The job commands of the Connector group in the Machine block (`specs/0064-machine-connector`),
//! whose state the other connector commands share.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    MAX_CLIENT_NAME, MAX_JOB_BYTES, Message, State as JobState, ToolChoice,
};
use curvyo_connector_io::Uuid;
use curvyo_connector_io::client::ClientError;
use curvyo_connector_io::job_send::SendError;
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::spki::SpkiHash;
use curvyo_storage_io::CredentialStore;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::connector_dial::{Gates, Turn, machine_of, open_machine};
use crate::connector_jog::JogRequest;
use crate::connector_link::{CommandAnswer, FileSendError, LinkError, SendAnswer};
use crate::connector_own::store_name;
use crate::connector_point::PointRequest;
use crate::connector_send::PendingSends;
use crate::connector_watch::{WatchView, emit};
use crate::device_keys::{OpenStore, StoreProblem};

/// The longest a job transfer may take.
const SEND_TIMEOUT: Duration = Duration::from_secs(120);
/// The file remembering where Send job last looked.
const JOB_DIR_FILE: &str = "connector-job-dir.txt";

/// What the app remembers between commands: the running watcher of each profile and the sends
/// that await their answer.
#[derive(Default)]
pub(crate) struct ConnectorState {
    pub(crate) watchers: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub(crate) pending: PendingSends,
    /// The held jogs (`specs/0118` J8).
    pub(crate) holds: crate::connector_jog::Holds,
    /// The looped frames (`specs/0140` slice 3a, adrs P2).
    pub(crate) frame_loops: crate::connector_frame_loop::FrameLoops,
    /// The key a connector in maintenance mode showed at Test, by profile and address: the first
    /// setup pins to it (`specs/crx6` C2). It never leaves this process.
    captured: Mutex<HashMap<String, SpkiHash>>,
    /// One login at a time per connector (`specs/0177` MM12).
    pub(crate) gates: Gates,
}

impl ConnectorState {
    fn captured_name(profile_id: &str, address: &str) -> String {
        format!("{profile_id}\n{}", address.trim())
    }

    pub(crate) fn capture_key(&self, profile_id: &str, address: &str, key: SpkiHash) {
        self.captured
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(Self::captured_name(profile_id, address), key);
    }

    pub(crate) fn captured_key(&self, profile_id: &str, address: &str) -> Option<SpkiHash> {
        self.captured
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&Self::captured_name(profile_id, address))
            .copied()
    }

    pub(crate) fn forget_captured_key(&self, profile_id: &str, address: &str) {
        self.captured
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&Self::captured_name(profile_id, address));
    }
}

/// The name of a profile's record in the credential store (addendum A8).
pub(crate) fn record_name(profile_id: &str) -> String {
    format!("connector/{profile_id}")
}

/// Removes the record of `profile_id`; nothing happens when there is none.
pub(crate) fn forget_record(
    store: &CredentialStore,
    profile_id: &str,
) -> Result<(), curvyo_storage_io::CredentialError> {
    store.remove(&record_name(profile_id))
}

pub(crate) fn valid_id(profile_id: &str) -> bool {
    curvyo_laser_core::is_profile_id(profile_id)
}

/// The stored record of a profile. Its pinned key and token stay in the credential store and in
/// this process; the webview gets fingerprints and states only.
pub(crate) fn load_record(
    app: &AppHandle,
    open: &OpenStore,
    profile_id: &str,
    address: &str,
) -> Result<PairingRecord, LinkError> {
    if !valid_id(profile_id) {
        return Err(LinkError::NotPaired);
    }
    let name = store_name(app, open, profile_id, address);
    let stored = open
        .with_keychain(app, |store| store.get(&name))
        .map_err(store_error)?
        .map_err(|e| LinkError::other(&e))?;
    let Some(bytes) = stored else {
        return adopted(app, open, profile_id, address).ok_or(LinkError::NotPaired);
    };
    PairingRecord::from_bytes(&bytes).map_err(|e| LinkError::other(&e))
}

/// The pairing another profile on the same connector has (`specs/0177` criterion 40).
fn adopted(
    app: &AppHandle,
    open: &OpenStore,
    profile_id: &str,
    address: &str,
) -> Option<PairingRecord> {
    let machines = crate::machine_profiles::machines_dir(app).ok()?;
    open.with_keychain(app, |store| {
        crate::connector_shared::adopt(store, &machines, profile_id, address)
    })
    .ok()?
}

pub(crate) fn store_error(problem: StoreProblem) -> LinkError {
    match problem {
        StoreProblem::NoStore => LinkError::NoCredentialStore,
        StoreProblem::Failed(message) => LinkError::other(&message),
    }
}

pub(crate) fn job_state(status: &Message) -> JobState {
    match status {
        Message::Status { state, .. } => *state,
        _ => JobState::NoController,
    }
}

/// The id of the job a `Ready` status carries, or of a start a member requested (an owner's
/// Confirm start, `specs/0128` A26): what `Start` needs, from any connection.
fn ready_job_id(status: &Message, list: Option<&Message>) -> Option<Uuid> {
    ready_job_of_status(status).or_else(|| first_waiting_id(status, list))
}

/// The first waiting job that is not interrupted, when the connector holds no job that is not
/// over: what Start takes then (`specs/0132` criterion 4).
fn first_waiting_id(status: &Message, list: Option<&Message>) -> Option<Uuid> {
    let free = matches!(
        status,
        Message::Status {
            state: JobState::Idle | JobState::Done { .. },
            ..
        }
    );
    match list {
        Some(Message::JobList { waiting, .. }) if free => waiting
            .iter()
            .find(|e| e.interrupted_at.is_none())
            .map(|e| e.job_id),
        _ => None,
    }
}

fn ready_job_of_status(status: &Message) -> Option<Uuid> {
    match status {
        Message::Status {
            state: JobState::Ready,
            job: Some(progress),
            ..
        }
        | Message::Status {
            state: JobState::AwaitingLocalStart,
            job: Some(progress),
            requested_by: Some(_),
            ..
        } => Some(progress.job_id),
        _ => None,
    }
}

/// This computer's name as the client name the connector checks, cut to its limit.
pub(crate) fn client_name() -> String {
    crate::devices::device_host_name()
        .chars()
        .take(MAX_CLIENT_NAME)
        .collect()
}

fn job_dir_file(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join(JOB_DIR_FILE))
}

fn pick_job_file(app: &AppHandle) -> Option<PathBuf> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Send job")
        .add_filter("G-code and text", &["gcode", "nc", "ngc", "txt"])
        .add_filter("All files", &["*"]);
    if let Some(dir) = job_dir_file(app)
        .and_then(|file| std::fs::read_to_string(file).ok())
        .map(PathBuf::from)
        .filter(|dir| dir.is_dir())
    {
        dialog = dialog.set_directory(dir);
    }
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let path = dialog.blocking_pick_file()?.into_path().ok()?;
    if let (Some(file), Some(dir)) = (job_dir_file(app), path.parent()) {
        let _ = curvyo_storage_io::ensure_parent_dir(&file);
        let _ = curvyo_storage_io::write_atomic(&file, dir.to_string_lossy().as_bytes());
    }
    Some(path)
}

fn send_file(
    connection: &mut curvyo_connector_io::client::Connection,
    path: &std::path::Path,
    name: &str,
) -> Result<curvyo_connector_io::job_send::SentJob, FileSendError> {
    let deadline = Instant::now() + SEND_TIMEOUT;
    let io = |_: std::io::Error| FileSendError::Unreadable;
    let size = std::fs::metadata(path).map_err(io)?.len();
    if size > MAX_JOB_BYTES {
        connection.announce_oversized(name, size, deadline)?;
        return Err(FileSendError::Send(SendError::Client(
            ClientError::Protocol("the connector accepted an oversized job".to_owned()),
        )));
    }
    let bytes = std::fs::read(path).map_err(io)?;
    // A byte outside UTF-8 becomes U+FFFD, which the connector refuses as "not ASCII".
    let text = String::from_utf8_lossy(&bytes);
    Ok(connection.send_file_text(name, &text, deadline)?)
}

/// Send job (Q13): the OS file dialog, then the transfer.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_send_job(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    machine_id: Option<String>,
) -> SendAnswer {
    // Asked before the file dialog: without a pairing or a machine there is nothing to pick for.
    if let Err(error) = load_record(&app, &open, &profile_id, &address) {
        return SendAnswer::Failed { error };
    }
    let profile = (&*profile_id, &*address, machine_id.as_deref());
    if machine_of(profile.2).is_none() {
        return SendAnswer::Failed {
            error: LinkError::NoMachinePicked,
        };
    }
    let Some(path) = pick_job_file(&app) else {
        return SendAnswer::Cancelled;
    };
    let name = path
        .file_name()
        .map_or_else(|| "job".to_owned(), |n| n.to_string_lossy().into_owned());
    emit(&app, &profile_id, WatchView::Sending { name: name.clone() });
    let mut connection = match open_machine(&app, &open, profile, Turn::Wait) {
        Ok((connection, _)) => connection,
        Err(error) => return SendAnswer::Failed { error },
    };
    match send_file(&mut connection, &path, &name) {
        Ok(sent) => SendAnswer::Ready {
            name,
            lines: sent.lines,
            bytes: sent.bytes,
        },
        Err(e) => SendAnswer::from_error(&name, e),
    }
}

/// The frame that waits or runs, from the status.
fn frame_id(status: &Message) -> Option<Uuid> {
    match status {
        Message::Status { frame_id, .. } => *frame_id,
        _ => None,
    }
}

/// The message a job button sends; `None` for an unknown command or a Start with no Ready job.
fn command_message(
    command: &str,
    status: &Message,
    list: Option<&Message>,
    jog: Option<JogRequest>,
    point: Option<PointRequest>,
) -> Option<Message> {
    Some(match command {
        "start" => Message::Start {
            job_id: ready_job_id(status, list)?,
        },
        "pause" => Message::Pause,
        "resume" => Message::Resume { skip_addons: false },
        // An owner's Resume without the add-on (`specs/qg91-machine-heads` criterion 53).
        "resume_without_addons" => Message::Resume { skip_addons: true },
        "stop" => Message::Stop,
        // The tool-change guide (`specs/3q0n` S7): an owner presses a row, or asks for the probe
        // again after it did not touch.
        "retry_change" => Message::RetryChange,
        other if other.starts_with("confirm_change_") => Message::ConfirmChangeRow {
            row: serde_json::from_value(serde_json::Value::String(
                other["confirm_change_".len()..].to_owned(),
            ))
            .ok()?,
        },
        // Leaves GRBL's alarm lock (`specs/0127` G14, Frage 239 B); only in `Alarm`.
        "unlock" => Message::Unlock,
        // The homing cycle (`specs/0118`); the connector refuses it while a job runs.
        "home" => Message::Home,
        // One step of the jog pad (`specs/0118` 16); a held press has its own commands.
        "jog" => jog?.message(false)?,
        // Zero X Y and Zero Z of a CNC page's jog pad (`specs/0161` criterion 97).
        "zero_xy" => Message::SetZero {
            axes: curvyo_connector_core::ZeroAxes::Xy,
        },
        "zero_z" => Message::SetZero {
            axes: curvyo_connector_core::ZeroAxes::Z,
        },
        // A press of the Focus point mode (`specs/0118` 34, adrs P10); owners only.
        "go_to_point" => point?.message()?,
        // The owner confirms a member's waiting frame with the frame's id (`specs/0118` 2b, F5).
        "confirm_frame" => Message::Start {
            job_id: frame_id(status)?,
        },
        _ => return None,
    })
}

/// Start, pause, resume, stop, unlock, home, jog, zero or go to point, over a fresh connection (Q15, Q16; `0127` G14;
/// `0118`).
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub(crate) fn connector_command(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    machine_id: Option<String>,
    command: String,
    jog: Option<JogRequest>,
    point: Option<PointRequest>,
) -> CommandAnswer {
    let profile = (&*profile_id, &*address, machine_id.as_deref());
    let turn = match &*command {
        "stop" | "pause" => Turn::AtOnce,
        _ => Turn::Wait,
    };
    let (mut connection, status) = match open_machine(&app, &open, profile, turn) {
        Ok(opened) => opened,
        Err(error) => return CommandAnswer::Failed { error },
    };
    let list = connection.job_list.as_ref();
    let Some(message) = command_message(&command, &status, list, jog, point) else {
        return CommandAnswer::WrongState;
    };
    match connection.command(&message, job_state(&status)) {
        Ok(_) => CommandAnswer::Done,
        Err(e) => CommandAnswer::from_error(e),
    }
}

/// A press in the job list (`specs/0132`): move, remove, run next automatically or restart an
/// interrupted job from its line (`specs/0118` 2e).
#[derive(Debug, serde::Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ListCall {
    Move {
        job_id: Uuid,
        from: u32,
        to: u32,
    },
    Remove {
        job_id: Uuid,
    },
    RunNext {
        job_id: Uuid,
        on: bool,
    },
    Restart {
        job_id: Uuid,
        line: u32,
    },
    /// Set reference point `index` (1 or 2) of a job to where the head stands
    /// (`specs/x0k2-continue-job` criterion 27).
    SetReference {
        job_id: Uuid,
        index: u8,
    },
    /// Continue an interrupted job at an entry point (`specs/x0k2-continue-job` adrs X4).
    Continue {
        job_id: Uuid,
        line: u32,
        /// A mill: the work offset the owner confirmed (x, y, z in mm).
        #[serde(default)]
        workpiece: Option<[f64; 3]>,
        /// A laser: the machine XY of the head on each reference point (mm), one or two.
        #[serde(default)]
        references: Vec<[f64; 2]>,
        /// A mill: `measured` after New tool and a finished measurement; absent means the same
        /// tool (adrs X7, Frage d3et B).
        #[serde(default)]
        tool: Option<ToolChoice>,
    },
}

impl ListCall {
    fn message(&self) -> Message {
        match self {
            Self::Continue {
                job_id,
                line,
                workpiece,
                references,
                tool,
            } => Message::ContinueJob {
                job_id: *job_id,
                line: *line,
                workpiece: workpiece.map(|v| v.map(curvyo_connector_core::Millimetres)),
                references: references
                    .iter()
                    .map(|r| r.map(curvyo_connector_core::Millimetres))
                    .collect(),
                tool: *tool,
            },
            &Self::SetReference { job_id, index } => Message::SetJobReference { job_id, index },
            &Self::Move { job_id, from, to } => Message::MoveJob { job_id, from, to },
            &Self::Remove { job_id } => Message::RemoveJob { job_id },
            &Self::RunNext { job_id, on } => Message::SetRunNext { job_id, on },
            &Self::Restart { job_id, line } => Message::RestartFromLine { job_id, line },
        }
    }
}

/// How a press in the list ended.
#[derive(Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ListAnswer {
    /// The connector took it; the list arrives on the watcher.
    Done,
    /// The job is not where the app saw it, or it is gone: the list is read again.
    Stale,
    /// Only an owner may.
    OwnerRequired,
    /// The connector refused a restart with this cause (`specs/0118` ux-notes W71).
    Refused {
        cause: String,
    },
    Failed {
        error: LinkError,
    },
}

/// Moves, removes or flags a job of the list over a fresh connection.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_list_command(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    machine_id: Option<String>,
    call: ListCall,
) -> ListAnswer {
    let profile = (&*profile_id, &*address, machine_id.as_deref());
    let (mut connection, status) = match open_machine(&app, &open, profile, Turn::Wait) {
        Ok(opened) => opened,
        Err(error) => return ListAnswer::Failed { error },
    };
    if let ListCall::SetReference { job_id, index } = call {
        return crate::connector_restart::set_reference(&mut connection, job_id, index);
    }
    if let ListCall::Restart { job_id, .. } | ListCall::Continue { job_id, .. } = call {
        return crate::connector_restart::restart_from_line(
            &mut connection,
            job_id,
            &call.message(),
        );
    }
    match connection.command(&call.message(), job_state(&status)) {
        Ok(_) => ListAnswer::Done,
        Err(ClientError::Protocol(code)) if code == "WrongState" || code == "UnknownJob" => {
            ListAnswer::Stale
        }
        Err(ClientError::Said { .. }) => ListAnswer::Stale,
        Err(ClientError::Protocol(code)) if code == "OwnerRequired" => ListAnswer::OwnerRequired,
        Err(e) => ListAnswer::Failed { error: e.into() },
    }
}

#[cfg(test)]
#[path = "connector_tests.rs"]
mod tests;
