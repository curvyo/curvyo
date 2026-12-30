//! The commands that start, show and stop the connector on this computer (`specs/0169`, ADR 0107
//! decision 12); the webview names a profile and settings, never a path or an argument.

use std::path::PathBuf;
use std::time::Duration;

use curvyo_connector_core::{
    Failure, LocalSettings, LocalStatus, Look, MAX_CLIENT_NAME, WAIT_SECONDS,
};
use curvyo_connector_io::config_file;
use curvyo_connector_io::ports::list_ports;
use curvyo_connector_io::record::PairingRecord;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::connector_local_run::{self as run, Deps, LocalProcess};
use crate::connector_own::{self as own, STATE_DIR, THIS_COMPUTER};
use crate::connector_setup::SetupView;
use crate::device_keys::OpenStore;

/// What the Status row and the buttons need.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LocalView {
    status: LocalStatus,
    text: String,
    look: Look,
    /// A Start found our connector running already.
    already_running: bool,
    /// A Stop was refused because a job runs.
    job_running: bool,
}

impl LocalView {
    pub(crate) fn of(status: LocalStatus, already_running: bool, job_running: bool) -> Self {
        let text = match (&status, already_running) {
            (LocalStatus::Running { port, .. }, true) => format!("Already running on port {port}"),
            _ => status.text(),
        };
        Self {
            look: status.look(),
            text,
            status,
            already_running,
            job_running,
        }
    }
}

fn failed(cause: Failure) -> LocalView {
    LocalView::of(LocalStatus::NotStarted { cause }, false, false)
}

fn state_dir(app: &AppHandle) -> Result<PathBuf, Failure> {
    app.path()
        .data_dir()
        .map(|dir| dir.join(STATE_DIR))
        .map_err(|e| Failure::Other {
            text: format!("the data folder is not available ({e})"),
        })
}

/// The app's record for the connector on this computer, whichever machine row asks.
fn owner_record(app: &AppHandle, open: &OpenStore) -> Option<PairingRecord> {
    let folders = own::Folders::of(app)?;
    open.with_keychain(app, |store| own::owner_record(store, &folders))
        .ok()
        .flatten()
}

/// Keeps a renewed token of that record.
fn keep_owner<'a>(app: &'a AppHandle, open: &'a OpenStore) -> impl Fn(&PairingRecord) + 'a {
    move |record: &PairingRecord| {
        let stored = open.with_keychain(app, |store| store.set(THIS_COMPUTER, &record.to_bytes()));
        if !matches!(stored, Ok(Ok(()))) {
            eprintln!("curvyo connector: the renewed token was not stored");
        }
    }
}

/// The serial ports of this computer, detected afresh (criterion 5).
#[tauri::command(async)]
pub(crate) fn connector_local_ports() -> Vec<String> {
    list_ports(std::path::Path::new("/dev"))
}

/// The settings the connector's `connector.toml` holds, `None` without a usable file.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_settings(app: AppHandle) -> Option<LocalSettings> {
    let dir = state_dir(&app).ok()?;
    let config = config_file::load(&dir).ok()??;
    Some(LocalSettings::from_config(&config))
}

/// The text rows of this computer's file when its controller is of a family the form does not
/// edit (`specs/crx6` criterion 7) or a fixed machine's frozen values (criterion 12); `None` for a form that can be edited or no file.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_other_kind(app: AppHandle) -> Option<SetupView> {
    let dir = state_dir(&app).ok()?;
    let config = config_file::load(&dir).ok()??;
    match crate::connector_setup::owner_view(&config, Vec::new()) {
        view @ (SetupView::Text { .. } | SetupView::Fixed { .. }) => Some(view),
        _ => None,
    }
}

/// How the connector stands: read from the file, the lock and a pinned `Hello`.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_status(
    app: AppHandle,
    open: State<'_, OpenStore>,
    process: State<'_, LocalProcess>,
) -> LocalView {
    let dir = match state_dir(&app) {
        Ok(dir) => dir,
        Err(cause) => return failed(cause),
    };
    let record = owner_record(&app, &open);
    let keep = keep_owner(&app, &open);
    LocalView::of(
        run::status(&dir, &process, record.as_ref(), &keep),
        false,
        false,
    )
}

/// Start: the file, then the program, then the answer of the connector.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_start(
    app: AppHandle,
    open: State<'_, OpenStore>,
    process: State<'_, LocalProcess>,
    profile_id: String,
    profile_name: String,
    settings: LocalSettings,
) -> LocalView {
    let dir = match state_dir(&app) {
        Ok(dir) => dir,
        Err(cause) => return failed(cause),
    };
    if !crate::connector::valid_id(&profile_id) {
        return failed(Failure::Other {
            text: "not a machine profile id".to_owned(),
        });
    }
    let record = owner_record(&app, &open);
    let program_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
        .unwrap_or_default();
    let client = client_name();
    let store_ready = || {
        open.with_keychain(&app, |_| ())
            .map_err(|_| "this computer has no credential store".to_owned())
    };
    let save_record = |record: &PairingRecord| {
        open.with_keychain(&app, |store| store.set(THIS_COMPUTER, &record.to_bytes()))
            .map_err(|_| "no credential store".to_owned())?
            .map_err(|e| e.to_string())
    };
    let launch = |state_dir: &std::path::Path| {
        let program = run::find_program(&program_dir)?;
        run::spawn(&program, state_dir).map(Some)
    };
    let deps = Deps {
        state_dir: &dir,
        wait: Duration::from_secs(WAIT_SECONDS),
        client_name: &client,
        store_ready: &store_ready,
        save_record: &save_record,
        launch: &launch,
    };
    let started = run::start(&deps, &process, record.as_ref(), &settings, &profile_name);
    LocalView::of(started.status, started.already_running, false)
}

/// Stop: `Shutdown { stop_running }` as the owner, then the end of the process.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_stop(
    app: AppHandle,
    open: State<'_, OpenStore>,
    process: State<'_, LocalProcess>,
    stop_running: bool,
) -> LocalView {
    let dir = match state_dir(&app) {
        Ok(dir) => dir,
        Err(cause) => return failed(cause),
    };
    let record = owner_record(&app, &open);
    let keep = keep_owner(&app, &open);
    let stopped = run::stop(
        &dir,
        Duration::from_secs(WAIT_SECONDS),
        &process,
        (record.as_ref(), &keep),
        stop_running,
    );
    LocalView::of(stopped.status, false, stopped.job_running)
}

fn client_name() -> String {
    crate::devices::device_host_name()
        .chars()
        .take(MAX_CLIENT_NAME)
        .collect()
}
