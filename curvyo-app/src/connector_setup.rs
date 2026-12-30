//! The setup commands of the app: read, change or first-set-up a connector over a fresh connection
//! (`specs/crx6` slice 1, ADR crx6 C1, C2). The answer shown is the connector's own, read back.

use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ConnectorConfig, ConnectorMode, ControllerInfo, ErrorCode, JobMode, LocalSettings, Message,
    OWNER_NEEDED, ReadOnlyCause, Role, SET_WITH_CTL, SetupAccess, Viewer, edits_controller,
    fixed_line, frozen_rows, other_kind_rows, setup_access, with_commas,
};
use curvyo_connector_io::client::{
    CONNECT_TIMEOUT, ClientError, Connection, DEFAULT_PORT, connect_on, open_paired_on,
};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::spki::SpkiHash;
use curvyo_connector_io::token::Token;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::connector::{ConnectorState, client_name, load_record, valid_id};
use crate::connector_link::LinkError;
use crate::connector_own::store_name;
use crate::device_keys::{OpenStore, StoreProblem};

/// One text row of a read-only form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SetupRow {
    label: String,
    value: String,
}

impl SetupView {
    /// The connector's name as the answer shows it.
    fn name(&self) -> Option<&str> {
        match self {
            Self::Form { settings, .. } | Self::Fixed { settings, .. } => settings.name.as_deref(),
            Self::Text { rows, .. } => rows
                .iter()
                .find(|r| r.label == "Name")
                .map(|r| r.value.as_str()),
            Self::Absent => None,
        }
    }
}

fn row(label: &str, value: impl Into<String>) -> SetupRow {
    SetupRow {
        label: label.to_owned(),
        value: value.into(),
    }
}

/// What the form shows of a connector's setup.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum SetupView {
    /// The fields: the setup as the connector holds it and the ports of its computer.
    Form {
        settings: Box<LocalSettings>,
        ports: Vec<String>,
    },
    /// A fixed machine: its frozen values as text rows with the line that says why, and the
    /// settings the other rows edit (`specs/crx6` criterion 12).
    Fixed {
        settings: Box<LocalSettings>,
        rows: Vec<SetupRow>,
        line: String,
    },
    /// Text rows and the line of the cause (a member, or a controller the form does not edit).
    Text {
        cause: ReadOnlyCause,
        line: &'static str,
        rows: Vec<SetupRow>,
    },
    /// A connector run with flags has no file to set up.
    Absent,
}

/// How a press ended.
#[derive(Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum SetupAnswer {
    /// The connector's setup as it is now (after a read, an Apply or a first setup).
    Shown { view: SetupView },
    /// The connector refused a value; its words, and the field they name.
    Refused { field: Option<String>, text: String },
    /// The connector refused the change because a job is held or the machine moves; its words.
    Busy { text: String },
    /// Only an owner may.
    OwnerRequired,
    /// The setup window of a fresh connector has closed.
    MaintenanceClosed,
    /// Nothing was sent, or the connection failed.
    Failed { error: LinkError },
}

fn failed(error: ClientError) -> SetupAnswer {
    SetupAnswer::Failed {
        error: error.into(),
    }
}

fn field_of(message: &str) -> Option<String> {
    message
        .split_once(": ")
        .map(|(field, _)| field.to_owned())
        .filter(|field| !field.contains(' '))
}

/// The answer to a refused request, from the connector's own `Error`.
fn refusal(code: ErrorCode, message: String) -> SetupAnswer {
    match code {
        ErrorCode::InvalidConfig => SetupAnswer::Refused {
            field: field_of(&message),
            text: message,
        },
        ErrorCode::WrongState => SetupAnswer::Busy { text: message },
        ErrorCode::OwnerRequired => SetupAnswer::OwnerRequired,
        ErrorCode::MaintenanceClosed => SetupAnswer::MaintenanceClosed,
        other => SetupAnswer::Failed {
            error: LinkError::other(&format!("{other:?}")),
        },
    }
}

/// How long an `ApplyConfig` may take: the connector swaps the controller link inside the request,
/// which is also what the failure line "No answer from the connector in 10 s" says.
const APPLY_TIMEOUT: Duration = Duration::from_secs(10);

fn ask_within(
    connection: &mut Connection,
    message: &Message,
    wait: Duration,
) -> Result<Message, SetupAnswer> {
    connection
        .request(message, Instant::now() + wait)
        .map_err(failed)
}

fn ask(connection: &mut Connection, message: &Message) -> Result<Message, SetupAnswer> {
    ask_within(connection, message, CONNECT_TIMEOUT)
}

/// A member's rows: what `Welcome` says, nothing when no controller is attached.
fn member_view(name: &str, controller: Option<&ControllerInfo>) -> SetupView {
    let mut rows = vec![row("Name", name)];
    if let Some(info) = controller {
        match info.mode {
            Some(JobMode::Laser) => rows.push(row("Machine kind", "Laser")),
            Some(JobMode::Spindle) => rows.push(row("Machine kind", "Mill")),
            None => {}
        }
        if let Some(port) = &info.port {
            rows.push(row("Port", port.clone()));
        }
        if let Some(baud) = info.baud {
            rows.push(row("Baud rate", with_commas(baud)));
        }
    }
    SetupView::Text {
        cause: ReadOnlyCause::OwnerNeeded,
        line: OWNER_NEEDED,
        rows,
    }
}

/// An owner's view of a configuration, with the ports `ListPorts` named.
pub(crate) fn owner_view(config: &ConnectorConfig, ports: Vec<String>) -> SetupView {
    let access = setup_access(Viewer::Owner, Some(&config.controller), config.fixed);
    if let SetupAccess::ReadOnly { cause } = access {
        let mut rows = vec![row("Name", config.name.clone())];
        rows.extend(
            other_kind_rows(&config.controller)
                .into_iter()
                .map(|(label, value)| row(label, value)),
        );
        return SetupView::Text {
            cause,
            line: cause.text(),
            rows,
        };
    }
    let mut settings = LocalSettings::from_config(config);
    settings.name = Some(config.name.clone());
    if access == SetupAccess::Frozen {
        return SetupView::Fixed {
            settings: Box::new(settings),
            rows: frozen_rows(config)
                .into_iter()
                .map(|(label, value)| row(label, value))
                .collect(),
            line: fixed_line(&config.name),
        };
    }
    SetupView::Form {
        settings: Box::new(settings),
        ports,
    }
}

fn config_of(connection: &mut Connection) -> Result<ConnectorConfig, SetupAnswer> {
    match ask(connection, &Message::GetConfig)? {
        Message::Config { config } => Ok(config),
        Message::Error { code, message } => Err(refusal(code, message)),
        other => Err(SetupAnswer::Failed {
            error: LinkError::other(&format!("{other:?}")),
        }),
    }
}

fn ports_of(connection: &mut Connection) -> Result<Vec<String>, SetupAnswer> {
    match ask(connection, &Message::ListPorts)? {
        Message::Ports { paths } => Ok(paths),
        Message::Error { code, message } => Err(refusal(code, message)),
        other => Err(SetupAnswer::Failed {
            error: LinkError::other(&format!("{other:?}")),
        }),
    }
}

/// The form of an open, logged-in connection: a member's rows from `Welcome` with no `GetConfig`,
/// an owner's setup from `GetConfig` and `ListPorts`.
pub(crate) fn read(connection: &mut Connection) -> SetupAnswer {
    let role = connection.session.as_ref().map(|(_, role)| *role);
    let viewer = if matches!(connection.greeting.mode, Some(ConnectorMode::Foreground)) {
        Viewer::Foreground
    } else if role == Some(Role::Owner) {
        Viewer::Owner
    } else {
        Viewer::Member
    };
    if viewer != Viewer::Owner {
        let view = match setup_access(viewer, None, false) {
            SetupAccess::ReadOnly { .. } => member_view(
                &connection.greeting.name,
                connection.greeting.controller.as_ref(),
            ),
            SetupAccess::Editable | SetupAccess::Frozen | SetupAccess::Absent => SetupView::Absent,
        };
        return SetupAnswer::Shown { view };
    }
    let config = match config_of(connection) {
        Ok(config) => config,
        Err(answer) => return answer,
    };
    let ports = match ports_of(connection) {
        Ok(ports) => ports,
        Err(answer) => return answer,
    };
    SetupAnswer::Shown {
        view: owner_view(&config, ports),
    }
}

/// An Apply: `GetConfig`, one `ApplyConfig` with the whole setup, then the connector's answer read
/// back. Nothing is sent for a setting the form refuses or a controller it does not edit.
pub(crate) fn apply(connection: &mut Connection, settings: &LocalSettings) -> SetupAnswer {
    let existing = match config_of(connection) {
        Ok(config) => config,
        Err(answer) => return answer,
    };
    if !edits_controller(&existing.controller) {
        return SetupAnswer::Refused {
            field: None,
            text: SET_WITH_CTL.to_owned(),
        };
    }
    if let Some(issue) = settings.issue() {
        return SetupAnswer::Refused {
            field: None,
            text: issue.start_cause().to_owned(),
        };
    }
    let config = settings.apply_machine(Some(existing), "");
    let message = Message::ApplyConfig {
        config,
        client_name: client_name(),
    };
    match ask_within(connection, &message, APPLY_TIMEOUT) {
        Ok(Message::ConfigApplied { .. }) => read(connection),
        Ok(Message::Error { code, message }) => refusal(code, message),
        Ok(other) => SetupAnswer::Failed {
            error: LinkError::other(&format!("{other:?}")),
        },
        Err(answer) => answer,
    }
}

/// What a first setup leaves: the owner's pairing, to store, and the answer for the form.
pub(crate) struct FirstSetup {
    pub(crate) record: PairingRecord,
}

/// The first setup of a connector in maintenance mode on a connection pinned to the key seen at
/// Test: one `ApplyConfig`, whose answer carries the owner token.
pub(crate) fn first(
    connection: &mut Connection,
    settings: &LocalSettings,
    fresh_name: &str,
) -> Result<FirstSetup, SetupAnswer> {
    if let Some(issue) = settings.issue() {
        return Err(SetupAnswer::Refused {
            field: None,
            text: issue.start_cause().to_owned(),
        });
    }
    let config = settings.apply_machine(None, fresh_name);
    let name = config.name.clone();
    let message = Message::ApplyConfig {
        config,
        client_name: client_name(),
    };
    match ask_within(connection, &message, APPLY_TIMEOUT)? {
        Message::ConfigApplied { token: Some(token) } => {
            let token = Token::from_hex(token.expose()).ok_or_else(|| SetupAnswer::Failed {
                error: LinkError::other(&"the connector sent a token that is not valid"),
            })?;
            Ok(FirstSetup {
                record: PairingRecord {
                    spki: connection.spki,
                    token,
                    connector_name: name,
                },
            })
        }
        Message::Error { code, message } => Err(refusal(code, message)),
        other => Err(SetupAnswer::Failed {
            error: LinkError::other(&format!("{other:?}")),
        }),
    }
}

fn store_problem(problem: StoreProblem) -> SetupAnswer {
    SetupAnswer::Failed {
        error: match problem {
            StoreProblem::NoStore => LinkError::NoCredentialStore,
            StoreProblem::Failed(message) => LinkError::other(&message),
        },
    }
}

/// Opens the form of a paired connector.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_setup_read(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
) -> SetupAnswer {
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => return SetupAnswer::Failed { error },
    };
    match crate::connector_token::open_record(
        &address,
        DEFAULT_PORT,
        &record,
        &crate::connector_token::keeper(&app, &open, &profile_id, &address),
    ) {
        Ok((mut connection, _status)) => read(&mut connection),
        Err(e) => failed(e),
    }
}

/// Apply: the changed setup goes to the connector, which answers with its own.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_setup_apply(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    settings: LocalSettings,
) -> SetupAnswer {
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => return SetupAnswer::Failed { error },
    };
    // A renewed token is stored at once and the rename below keeps it, not the old one.
    let renewed = std::cell::RefCell::new(None);
    let keep = |next: &PairingRecord| {
        crate::connector_token::keeper(&app, &open, &profile_id, &address)(next);
        *renewed.borrow_mut() = Some(crate::connector_token::with_token(next, &next.token));
    };
    let mut connection =
        match crate::connector_token::open_record(&address, DEFAULT_PORT, &record, &keep) {
            Ok((connection, _status)) => connection,
            Err(e) => return failed(e),
        };
    let record = renewed.into_inner().unwrap_or(record);
    let answer = apply(&mut connection, &settings);
    // A renamed connector keeps the record's name in step, as `curvyoctl` keeps its known name:
    // the name the connector answered with, not the one typed.
    if let SetupAnswer::Shown { view } = &answer
        && let Some(name) = view.name()
        && name != record.connector_name
    {
        let renamed = PairingRecord {
            spki: record.spki,
            token: record.token,
            connector_name: name.to_owned(),
        };
        let slot = store_name(&app, &open, &profile_id, &address);
        let stored = open.with_keychain(&app, |store| store.set(&slot, &renamed.to_bytes()));
        match stored {
            Ok(Ok(())) => {}
            Ok(Err(e)) => eprintln!("curvyo connector: the new name could not be stored: {e}"),
            Err(problem) => {
                eprintln!("curvyo connector: the new name could not be stored: {problem:?}");
            }
        }
    }
    answer
}

/// The failure line of a first setup whose token could not be stored: the connector is set up, so
/// only a reset at its host gives access again.
const NOT_STORED: &str = "Set up, but this app holds no access: reset the connector at its host";

/// What a first setup takes from outside, so its order is tested without a window.
pub(crate) struct FirstDeps<'a> {
    /// The credential store is there: asked before anything is sent, because the token comes back once.
    pub(crate) store_ready: &'a dyn Fn() -> Result<(), SetupAnswer>,
    /// The key the connector showed at Test; without it nothing is sent.
    pub(crate) captured: Option<SpkiHash>,
    /// Keeps the owner's record in the store.
    pub(crate) save: &'a dyn Fn(&PairingRecord) -> Result<(), SetupAnswer>,
}

/// The first setup in its order: the store, the key Test captured, a connection pinned to it, one
/// `ApplyConfig`, the owner's record, then the form as the connector now holds it.
pub(crate) fn first_setup(
    deps: &FirstDeps<'_>,
    address: &str,
    settings: &LocalSettings,
    fresh_name: &str,
) -> SetupAnswer {
    if let Err(answer) = (deps.store_ready)() {
        return answer;
    }
    let Some(captured) = deps.captured else {
        return SetupAnswer::Failed {
            error: LinkError::other(&"no key was captured: Test connection first"),
        };
    };
    let mut connection = match connect_on(
        address,
        DEFAULT_PORT,
        PinMode::Expect(captured),
        CONNECT_TIMEOUT,
    ) {
        Ok(connection) => connection,
        Err(e) => return failed(e),
    };
    let made = match first(&mut connection, settings, fresh_name) {
        Ok(made) => made,
        Err(answer) => return answer,
    };
    // Past this point the connector is owned by this token: a store that fails now loses it.
    if let Err(answer) = (deps.save)(&made.record) {
        if let SetupAnswer::Failed { error } = &answer {
            eprintln!("curvyo connector: the owner's token was not stored: {error:?}");
        }
        return SetupAnswer::Failed {
            error: LinkError::Other {
                message: NOT_STORED.to_owned(),
            },
        };
    }
    match open_paired_on(
        address,
        DEFAULT_PORT,
        made.record.spki,
        &made.record.token,
        CONNECT_TIMEOUT,
    ) {
        Ok((mut paired, _status)) => read(&mut paired),
        Err(e) => failed(e),
    }
}

/// The first setup of the connector Test found in maintenance mode.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_setup_first(
    app: AppHandle,
    open: State<'_, OpenStore>,
    state: State<'_, ConnectorState>,
    profile_id: String,
    profile_name: String,
    address: String,
    settings: LocalSettings,
) -> SetupAnswer {
    if !valid_id(&profile_id) {
        return SetupAnswer::Failed {
            error: LinkError::NotPaired,
        };
    }
    let store_ready = || open.with_keychain(&app, |_| ()).map_err(store_problem);
    let slot = store_name(&app, &open, &profile_id, &address);
    let save = |record: &PairingRecord| match open
        .with_keychain(&app, |store| store.set(&slot, &record.to_bytes()))
    {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(SetupAnswer::Failed {
            error: LinkError::other(&e),
        }),
        Err(problem) => Err(store_problem(problem)),
    };
    let deps = FirstDeps {
        store_ready: &store_ready,
        captured: state.captured_key(&profile_id, &address),
        save: &save,
    };
    let answer = first_setup(&deps, &address, &settings, &profile_name);
    if matches!(answer, SetupAnswer::Shown { .. }) {
        state.forget_captured_key(&profile_id, &address);
    }
    answer
}

#[cfg(test)]
#[path = "connector_setup_tests.rs"]
mod tests;
