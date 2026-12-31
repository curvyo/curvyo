//! The setup commands of the app: read, change or first-set-up a connector over a fresh connection
//! (`specs/crx6` slice 1, ADR crx6 C1, C2). The answer shown is the connector's own, read back.

use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ConfigEdit, ConnectorConfig, ConnectorMode, ErrorCode, LocalSettings, MachineId, Message, Role,
    SET_WITH_CTL, SetupAccess, SetupRead, Viewer, device_holder, edits_controller, setup_access,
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
use crate::connector_dial::{machine_of, open_connector};
use crate::connector_link::LinkError;
use crate::connector_list_edit::ListNow;
use crate::connector_own::store_name;
use crate::connector_setup_view::{DeviceOffer, SetupView, member_view, owner_view};
use crate::connector_token::keeper;
use crate::device_keys::{OpenStore, StoreProblem};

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
    /// The machine list was edited (`specs/0177` criterion 53): the id a new machine got, and the
    /// list as it is now, unless it could not be read again.
    Edited {
        added: Option<MachineId>,
        machines: Option<ListNow>,
    },
    /// What the controller pick of a new machine offers.
    Devices {
        #[serde(flatten)]
        devices: DeviceOffer,
    },
    /// The connector refused a value; its words, and the field they name.
    Refused { field: Option<String>, text: String },
    /// The connector refused the change because a job is held or the machine moves; its words.
    Busy { text: String },
    /// Somebody else changed a value the form shows, or removed its machine: nothing was changed
    /// and the form reads again (`specs/0177` criterion 50).
    Changed,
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

/// The key a refusal names, inside its machine: `machines[Old router].controller.baud: ...` is
/// about `controller.baud`. A machine's name may hold spaces, a key none.
fn field_of(message: &str) -> Option<String> {
    let inside = match message.strip_prefix("machines[") {
        Some(named) => named.split_once("].")?.1,
        None => message,
    };
    inside
        .split_once(": ")
        .map(|(field, _)| field.to_owned())
        .filter(|field| !field.contains(' '))
}

/// The answer to a refused request, from the connector's own `Error`.
pub(crate) fn refusal(code: ErrorCode, message: String) -> SetupAnswer {
    match code {
        ErrorCode::InvalidConfig => SetupAnswer::Refused {
            field: field_of(&message),
            text: message,
        },
        ErrorCode::ConfigChanged | ErrorCode::UnknownMachine => SetupAnswer::Changed,
        ErrorCode::WrongState => SetupAnswer::Busy { text: message },
        ErrorCode::OwnerRequired => SetupAnswer::OwnerRequired,
        ErrorCode::MaintenanceClosed => SetupAnswer::MaintenanceClosed,
        other => SetupAnswer::Failed {
            error: LinkError::other(&format!("{other:?}")),
        },
    }
}

/// How long a change may take: the connector swaps the controller link inside the request,
/// which is also what the failure line "No answer from the connector in 10 s" says.
pub(crate) const APPLY_TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) fn ask_within(
    connection: &mut Connection,
    message: &Message,
    wait: Duration,
) -> Result<Message, SetupAnswer> {
    connection
        .request(message, Instant::now() + wait)
        .map_err(failed)
}

pub(crate) fn ask(connection: &mut Connection, message: &Message) -> Result<Message, SetupAnswer> {
    ask_within(connection, message, CONNECT_TIMEOUT)
}

pub(crate) fn config_of(connection: &mut Connection) -> Result<ConnectorConfig, SetupAnswer> {
    match ask(connection, &Message::GetConfig)? {
        Message::Config { config } => Ok(config),
        Message::Error { code, message } => Err(refusal(code, message)),
        other => Err(SetupAnswer::Failed {
            error: LinkError::other(&format!("{other:?}")),
        }),
    }
}

pub(crate) fn ports_of(connection: &mut Connection) -> Result<Vec<String>, SetupAnswer> {
    match ask(connection, &Message::ListPorts)? {
        Message::Ports { paths } => Ok(paths),
        Message::Error { code, message } => Err(refusal(code, message)),
        other => Err(SetupAnswer::Failed {
            error: LinkError::other(&format!("{other:?}")),
        }),
    }
}

/// `answer`, with the machine that has the device in the row's words when the connector refused it
/// to the machine `own` (`specs/0177` UX notes 6.2: "Controller: used by Router").
pub(crate) fn name_holder(
    answer: SetupAnswer,
    own: impl FnOnce() -> Option<String>,
) -> SetupAnswer {
    match &answer {
        SetupAnswer::Refused {
            field: Some(field),
            text,
        } if field == "machines" => own()
            .and_then(|own| device_holder(text, &own).map(str::to_owned))
            .map_or(answer, |holder| SetupAnswer::Refused {
                field: Some("controller.kind".to_owned()),
                text: format!("controller.kind: used by {holder}"),
            }),
        _ => answer,
    }
}

/// The form of an open, logged-in connection: a member's rows from `Welcome` with no `GetConfig`,
/// an owner's setup of `machine` from `GetConfig` and `ListPorts`.
pub(crate) fn read(connection: &mut Connection, machine: Option<MachineId>) -> SetupAnswer {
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
    let view = owner_view(&config, machine, DeviceOffer::of(&config, ports));
    SetupAnswer::Shown { view }
}

/// The edits of an Apply: from what the form read to what it holds.
///
/// # Errors
/// The refusal of a value the form would refuse, or of a controller it does not edit.
pub(crate) fn edits_of(
    from: &SetupRead,
    settings: &LocalSettings,
) -> Result<Vec<ConfigEdit>, SetupAnswer> {
    let refused = |text: &str| SetupAnswer::Refused {
        field: None,
        text: text.to_owned(),
    };
    let own;
    let settings = match &from.machine {
        Some(m) if !edits_controller(&m.fields.controller) => return Err(refused(SET_WITH_CTL)),
        Some(_) => settings,
        None => {
            own = settings.connector_part();
            &own
        }
    };
    if let Some(issue) = settings.issue() {
        return Err(refused(issue.start_cause()));
    }
    Ok(from.edits(settings))
}

/// An Apply: one `EditConfig` from what the form read, `from`, to `settings`, then the
/// connector's setup read back. Nothing is sent when nothing differs or the form refuses a value.
pub(crate) fn apply(
    connection: &mut Connection,
    from: &SetupRead,
    settings: &LocalSettings,
) -> SetupAnswer {
    let machine = from.machine.as_ref().map(|m| m.id);
    let edits = match edits_of(from, settings) {
        Ok(edits) if edits.is_empty() => return read(connection, machine),
        Ok(edits) => edits,
        Err(answer) => return answer,
    };
    match ask_within(connection, &Message::EditConfig { edits }, APPLY_TIMEOUT) {
        Ok(Message::ConfigApplied { .. }) => read(connection, machine),
        Ok(Message::Error { code, message }) => name_holder(refusal(code, message), || {
            let config = config_of(connection).ok()?;
            Some(config.machine(machine?)?.name.clone())
        }),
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
        Message::ConfigApplied {
            token: Some(token), ..
        } => {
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
    machine_id: Option<String>,
) -> SetupAnswer {
    let profile = (&*profile_id, &*address, machine_id.as_deref());
    match open_connector(&app, &open, profile) {
        Ok(mut connection) => read(&mut connection, machine_of(machine_id.as_deref())),
        Err(error) => SetupAnswer::Failed { error },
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
    machine_id: Option<String>,
    from: SetupRead,
    settings: LocalSettings,
) -> SetupAnswer {
    let profile = (&*profile_id, &*address, machine_id.as_deref());
    let mut connection = match open_connector(&app, &open, profile) {
        Ok(connection) => connection,
        Err(error) => return SetupAnswer::Failed { error },
    };
    let answer = apply(&mut connection, &from, &settings);
    follow_name(&app, &open, (&profile_id, &address), &answer);
    answer
}

/// A renamed connector keeps the record's name in step, as `curvyoctl` keeps its known name: the
/// name the connector answered with, not the one typed.
pub(crate) fn follow_name(
    app: &AppHandle,
    open: &OpenStore,
    (profile_id, address): (&str, &str),
    answer: &SetupAnswer,
) {
    if let SetupAnswer::Shown { view } = answer
        && let Some(name) = view.name()
        && let Ok(record) = load_record(app, open, profile_id, address)
        && name != record.connector_name
    {
        keeper(app, open, profile_id, address)(&PairingRecord {
            connector_name: name.to_owned(),
            ..record
        });
    }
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
        Ok((mut paired, _status)) => read(&mut paired, None),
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
