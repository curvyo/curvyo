//! The commands that start, show and stop the connector on this computer (`specs/0169`, ADR 0107
//! decision 12); the webview names a profile and settings, never a path or an argument.

use std::path::{Path, PathBuf};
use std::time::Duration;

use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, Failure, LocalSettings, LocalStatus, Look, MachineId,
    MachineKind, NextStart, WAIT_SECONDS,
};
use curvyo_connector_io::config_file;
use curvyo_connector_io::local_setup;
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::running_file::Running;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::connector::client_name;
use crate::connector_dial::machine_of;
use crate::connector_local_run::{self as run, Deps, LocalProcess, Wanted};
use crate::connector_own::{self as own, STATE_DIR, THIS_COMPUTER};
use crate::connector_program as program;
use crate::connector_setup_view::{DeviceOffer, SetupView, machine_in, owner_view};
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
    /// The rows that apply at the connector's next start (`specs/0177` criterion 59).
    pub(crate) next_start: NextStart,
    /// The machines of the connector on this computer.
    pub(crate) machines: Vec<MachineId>,
    /// The connector's name, as its file has it; empty without a file.
    pub(crate) name: String,
    /// What the file says of each machine, for a connector that does not answer (`specs/0177`
    /// criterion 19).
    pub(crate) listed: Vec<LocalMachine>,
}

/// One machine of this computer's `connector.toml`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct LocalMachine {
    /// Empty for a file of an older format, before its first start or edit.
    id: String,
    name: String,
    kind: &'static str,
    spindle: bool,
    fixed: bool,
    /// The jobs in its list, which a stopped connector keeps (criterion 29).
    waiting: usize,
}

impl LocalMachine {
    /// The machines of `config`, the file in `dir`.
    pub(crate) fn all(dir: &Path, config: &ConnectorConfig) -> Vec<Self> {
        config.machines.iter().map(|m| Self::of(dir, m)).collect()
    }

    fn of(dir: &Path, machine: &ConnectorMachine) -> Self {
        let kind = machine.controller.kind();
        Self {
            id: machine.id.map(|id| id.to_string()).unwrap_or_default(),
            name: machine.name.clone(),
            kind,
            spindle: MachineKind::of_controller(&machine.controller) == MachineKind::Mill,
            fixed: machine.fixed,
            waiting: machine
                .id
                .map_or(0, |id| local_setup::waiting_jobs(dir, id)),
        }
    }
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
            next_start: NextStart::default(),
            machines: Vec::new(),
            name: String::new(),
            listed: Vec::new(),
        }
    }

    /// The view with what the files in `dir` say beside the status.
    pub(crate) fn with_files(self, dir: &Path) -> Self {
        let Some(config) = config_file::load(dir).ok().flatten() else {
            return self;
        };
        let next = |running: Running| NextStart::of(&config, running.listen, running.advertise);
        Self {
            next_start: Running::read(dir).map(next).unwrap_or_default(),
            machines: config.machines.iter().filter_map(|m| m.id).collect(),
            listed: LocalMachine::all(dir, &config),
            name: config.name,
            ..self
        }
    }
}

fn failed(cause: Failure) -> LocalView {
    LocalView::of(LocalStatus::NotStarted { cause }, false, false)
}

pub(crate) fn state_dir(app: &AppHandle) -> Result<PathBuf, Failure> {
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

/// The rows of the form for `machine` as `config` holds them.
pub(crate) fn settings_in(config: &ConnectorConfig, machine: Option<MachineId>) -> LocalSettings {
    LocalSettings {
        name: Some(config.name.clone()),
        ..LocalSettings::of_machine(config, machine_in(config, machine).ok())
    }
}

/// The settings the connector's `connector.toml` holds for the profile's machine, `None` without
/// a usable file.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_settings(
    app: AppHandle,
    machine_id: Option<String>,
) -> Option<LocalSettings> {
    let dir = state_dir(&app).ok()?;
    let config = config_file::load(&dir).ok()??;
    Some(settings_in(&config, machine_of(machine_id.as_deref())))
}

/// The text rows of this computer's file when its controller is of a family the form does not
/// edit (`specs/crx6` criterion 7) or a fixed machine's frozen values (criterion 12); `None` for a form that can be edited or no file.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_local_other_kind(
    app: AppHandle,
    machine_id: Option<String>,
) -> Option<SetupView> {
    let dir = state_dir(&app).ok()?;
    let config = config_file::load(&dir).ok()??;
    let machine = machine_of(machine_id.as_deref());
    match owner_view(&config, machine, DeviceOffer::default()) {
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
    .with_files(&dir)
}

/// Start: the file, then the program, then the answer of the connector.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub(crate) fn connector_local_start(
    app: AppHandle,
    open: State<'_, OpenStore>,
    process: State<'_, LocalProcess>,
    profile_id: String,
    profile_name: String,
    machine_id: Option<String>,
    settings: LocalSettings,
    drafts: Option<Vec<(MachineId, LocalSettings)>>,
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
        let program = program::find_program(&program_dir)?;
        program::spawn(&program, state_dir).map(Some)
    };
    let deps = Deps {
        state_dir: &dir,
        wait: Duration::from_secs(WAIT_SECONDS),
        client_name: &client,
        store_ready: &store_ready,
        save_record: &save_record,
        launch: &launch,
    };
    let wanted = Wanted {
        settings: &settings,
        profile_name: &profile_name,
        machine: machine_of(machine_id.as_deref()),
        drafts: &drafts.unwrap_or_default(),
    };
    let started = run::start(&deps, &process, record.as_ref(), &wanted);
    LocalView::of(started.status, started.already_running, false).with_files(&dir)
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
    LocalView::of(stopped.status, false, stopped.job_running).with_files(&dir)
}
