//! The commands for a profile's pairing with a connector, whose key never reaches the webview.

use std::time::Instant;

use curvyo_connector_core::Message;
use curvyo_connector_io::client::{
    CONNECT_TIMEOUT, ClientError, Connection, DEFAULT_PORT, connect, connect_on,
};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::spki::SpkiHash;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::connector::{ConnectorState, client_name, load_record, store_error, valid_id};
use crate::connector_dial::{machine_of, open_connector};
use crate::connector_link::{
    LinkError, OTHER_TEXT, PairAnswer, PairingView, TestAnswer, effective_role, owner_label,
};
use crate::connector_own::{THIS_COMPUTER, store_name};
use crate::connector_shared;
use crate::connector_watch::stop_watcher;
use crate::device_keys::{OpenStore, StoreProblem};
use crate::machine_profiles::machines_dir;

/// What the row shows of a stored pairing without any connection.
#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum PairingState {
    None,
    Paired(PairingView),
    NoStore,
    Failed { message: String },
}

/// The stored pairing of `profile_id`, for the trust block.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_pairing(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
) -> PairingState {
    match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => PairingState::Paired(PairingView {
            connector_name: record.connector_name,
            fingerprint: record.spki.fingerprint(),
            this_computer: store_name(&app, &open, &profile_id, &address) == THIS_COMPUTER,
        }),
        Err(LinkError::NotPaired) => PairingState::None,
        Err(LinkError::NoCredentialStore) => PairingState::NoStore,
        Err(e) => PairingState::Failed {
            message: match e {
                LinkError::Other { message } => message,
                _ => OTHER_TEXT.to_owned(),
            },
        },
    }
}

/// Test connection, and the status read on opening the block (Q11, Q16).
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_test(
    app: AppHandle,
    open: State<'_, OpenStore>,
    state: State<'_, ConnectorState>,
    profile_id: String,
    address: String,
    machine_id: Option<String>,
) -> TestAnswer {
    let profile = (&*profile_id, &*address, machine_id.as_deref());
    match open_connector(&app, &open, profile) {
        Err(LinkError::NotPaired) => {
            let (answer, key) = run_test_unpaired(&address, DEFAULT_PORT);
            if let Some(key) = key {
                state.capture_key(&profile_id, &address, key);
            }
            answer
        }
        opened => run_test(opened, machine_of(profile.2)),
    }
}

/// The test of a profile without a pairing: only a connector in maintenance mode is told apart
/// (`specs/0128` UX notes 8.4); anything else is "Not paired". A connector in maintenance mode
/// also gives the key it showed, for the first setup to pin, and the ports it lists.
fn run_test_unpaired(address: &str, default_port: u16) -> (TestAnswer, Option<SpkiHash>) {
    let not_paired = || {
        (
            TestAnswer::Failed {
                error: LinkError::NotPaired,
            },
            None,
        )
    };
    let Ok(mut connection) = connect_on(address, default_port, PinMode::Capture, CONNECT_TIMEOUT)
    else {
        return not_paired();
    };
    let Some(curvyo_connector_core::ConnectorMode::Maintenance { closes_in_s }) =
        connection.greeting.mode.clone()
    else {
        return not_paired();
    };
    let ports = match connection.request(&Message::ListPorts, Instant::now() + CONNECT_TIMEOUT) {
        Ok(Message::Ports { paths }) => paths,
        _ => Vec::new(),
    };
    let key = connection.spki;
    let answer = TestAnswer::Maintenance {
        protocol: connection.greeting.protocol,
        version: connection.greeting.version.clone(),
        fingerprint: key.fingerprint(),
        closes_in_s,
        ports,
    };
    (answer, Some(key))
}

/// The test itself, on a connection of the profile's connector: what it says of itself, its
/// machines and the profile's one.
pub(crate) fn run_test(
    opened: Result<Connection, LinkError>,
    machine: Option<curvyo_connector_core::MachineId>,
) -> TestAnswer {
    let mut connection = match opened {
        Ok(connection) => connection,
        Err(error) => return TestAnswer::Failed { error },
    };
    let picked = machine
        .ok_or(ClientError::NoMachinePicked)
        .and_then(|id| connection.pick(id, Instant::now() + CONNECT_TIMEOUT));
    let (status, machine_error) = match picked {
        Ok(status) => (Some(Box::new(status)), None),
        Err(e @ (ClientError::NoMachinePicked | ClientError::MachineRemoved)) => {
            (None, Some(e.into()))
        }
        Err(e) => return TestAnswer::Failed { error: e.into() },
    };
    let greeting = connection.greeting.clone();
    TestAnswer::Connected {
        controller: TestAnswer::controller_name(greeting.controller.clone()),
        controller_info: greeting.controller.map(Box::new),
        protocol: greeting.protocol,
        version: greeting.version,
        connector_name: greeting.name,
        machines: connection.machines.clone(),
        status,
        machine_error,
        role: effective_role(
            greeting.mode.as_ref(),
            connection.session.as_ref().map(|(_, role)| *role),
        ),
        client_name: connection.session.as_ref().map(|(name, _)| name.clone()),
        owner_label: owner_label(greeting.mode.as_ref()),
        canonical: greeting.formats.as_ref().map(|f| f.canonical.clone()),
        config_formats: greeting
            .formats
            .as_ref()
            .map(curvyo_connector_core::Formats::config_versions),
        frame_loop: greeting.frame.map(|f| f.looped),
        frame_power_cap: greeting.frame.map(|f| f.power_cap_permille),
    }
}

/// Pairs with the typed code (Q5 to Q7).
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_pair(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    code: String,
) -> PairAnswer {
    if !valid_id(&profile_id) {
        return PairAnswer::Failed {
            error: LinkError::NotPaired,
        };
    }
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    let mut connection = match connect(&address, PinMode::Capture, CONNECT_TIMEOUT) {
        Ok(connection) => connection,
        Err(e) => return PairAnswer::Failed { error: e.into() },
    };
    // A connector in maintenance mode takes no pairing (`specs/0128` A3, A26).
    if matches!(
        connection.greeting.mode,
        Some(curvyo_connector_core::ConnectorMode::Maintenance { .. })
    ) {
        return PairAnswer::Failed {
            error: LinkError::InMaintenance,
        };
    }
    let record = match connection.pair(&code, &client_name(), deadline) {
        Ok(record) => record,
        Err(e) => return e.into(),
    };
    let name = store_name(&app, &open, &profile_id, &address);
    let machines = machines_dir(&app).unwrap_or_default();
    let saved = open.with_keychain(&app, |store| {
        let before = connector_shared::stored(store, &name);
        connector_shared::keep(store, &machines, &name, &record)
            .map(|()| before.is_some_and(|old| old.spki != record.spki))
    });
    match saved {
        Ok(Ok(new_key)) => PairAnswer::Paired {
            connector_name: record.connector_name,
            fingerprint: record.spki.fingerprint(),
            machines: connection.machines.iter().map(|m| m.id).collect(),
            new_key,
        },
        Ok(Err(e)) => PairAnswer::Failed {
            error: LinkError::other(&e),
        },
        Err(problem) => PairAnswer::Failed {
            error: store_error(problem),
        },
    }
}

/// Forget pairing (Q10a): the record goes, with the copies of the other profiles on that
/// connector (`specs/0177` criterion 40), and the watcher stops.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_forget(
    app: AppHandle,
    open: State<'_, OpenStore>,
    state: State<'_, ConnectorState>,
    profile_id: String,
) -> Result<(), String> {
    if !valid_id(&profile_id) {
        return Err("not a machine profile id".to_owned());
    }
    stop_watcher(&state, &profile_id);
    let machines = machines_dir(&app)?;
    match open.with_keychain(&app, |store| {
        connector_shared::forget(store, &machines, &profile_id)
    }) {
        Ok(result) => result.map_err(|e| e.to_string()),
        Err(StoreProblem::NoStore) => Ok(()),
        Err(StoreProblem::Failed(message)) => Err(message),
    }
}

#[cfg(test)]
#[path = "connector_pairing_tests.rs"]
mod tests;
