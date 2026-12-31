//! Picks the stored pairing a machine profile uses: the connector on this computer has one
//! pairing for the whole app (`specs/crx6`), every other connector one per profile.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use curvyo_connector_core::{ConnectorConfig, Role, local_address, port_here};
use curvyo_connector_io::clients::{ClientRecord, Clients};
use curvyo_connector_io::config_file;
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::running_file::Running;
use curvyo_connector_io::state_dir;
use curvyo_storage_io::CredentialStore;
use tauri::{AppHandle, Manager};

use crate::connector::record_name;
use crate::connector_shared::stored;
use crate::device_keys::OpenStore;

/// The name of the app's record for the connector on this computer. No profile's name: those
/// start with `connector/`.
pub(crate) const THIS_COMPUTER: &str = "connector-this-computer";

/// The one local connector's folder inside the data directory (ADR 0107 decision 3).
pub(crate) const STATE_DIR: &str = "curvyo-connector";

/// Where the local connector and the machine records live.
pub(crate) struct Folders {
    /// The connector's state directory.
    pub(crate) state: PathBuf,
    /// The machine profile records.
    pub(crate) machines: PathBuf,
}

impl Folders {
    pub(crate) fn of(app: &AppHandle) -> Option<Self> {
        Some(Self {
            state: app.path().data_dir().ok()?.join(STATE_DIR),
            machines: crate::machine_profiles::machines_dir(app).ok()?,
        })
    }
}

/// The port the connector on `dir` uses: the one it runs on, else the one `config` names for its
/// start (`specs/0177` MM17).
pub(crate) fn port_in_use(dir: &Path, config: Option<&ConnectorConfig>) -> u16 {
    Running::read(dir)
        .map_or_else(|| local_address(config), |r| r.listen)
        .port()
}

/// Where this app reaches the connector on `dir`: this computer at [`port_in_use`].
pub(crate) fn address_in_use(dir: &Path) -> String {
    let config = config_file::load(dir).ok().flatten();
    SocketAddr::from(([127, 0, 0, 1], port_in_use(dir, config.as_ref()))).to_string()
}

/// Whether `address` means the connector in `folders`: empty, or this computer at the port it
/// uses.
fn is_ours(folders: &Folders, address: &str) -> bool {
    if address.trim().is_empty() {
        return true;
    }
    port_here(address).is_some_and(|port| {
        let config = config_file::load(&folders.state).ok().flatten();
        port_in_use(&folders.state, config.as_ref()) == port
    })
}

fn owns(clients: &[ClientRecord], record: &PairingRecord) -> bool {
    let hash = record.token.sha256_hex();
    clients.iter().any(|client| {
        Role::from(client.role) == Role::Owner
            && (client.token_sha256 == hash || client.next_sha256.as_deref() == Some(&hash))
    })
}

/// The app's record for the connector on this computer, by its key. An install from before this
/// record kept the owner's pairing under the profile that started the connector: that one is
/// copied, told from a member's by `clients.json`.
pub(crate) fn owner_record(store: &CredentialStore, folders: &Folders) -> Option<PairingRecord> {
    let spki = state_dir::fingerprint(&folders.state).ok()?;
    let ours = |record: &PairingRecord| record.spki == spki;
    if let Some(record) = stored(store, THIS_COMPUTER).filter(ours) {
        return Some(record);
    }
    let clients = Clients::new(&folders.state).list().ok()?;
    let found = std::fs::read_dir(&folders.machines)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let id = curvyo_laser_core::record_id(entry.file_name().to_str()?)?.to_owned();
            stored(store, &record_name(&id))
        })
        .find(|record| ours(record) && owns(&clients, record))?;
    if let Err(e) = store.set(THIS_COMPUTER, &found.to_bytes()) {
        eprintln!("curvyo connector: the pairing was not taken over: {e}");
    }
    Some(found)
}

/// The name under which the pairing of `profile_id` at `address` is read and written. The
/// address is the one the command connects to, never one read from disk, which may lag.
pub(crate) fn name_in(
    store: &CredentialStore,
    folders: &Folders,
    profile_id: &str,
    address: &str,
) -> String {
    if is_ours(folders, address) && owner_record(store, folders).is_some() {
        THIS_COMPUTER.to_owned()
    } else {
        record_name(profile_id)
    }
}

/// [`name_in`] for a command; without folders or a store it is the profile's own name.
pub(crate) fn store_name(
    app: &AppHandle,
    open: &OpenStore,
    profile_id: &str,
    address: &str,
) -> String {
    Folders::of(app)
        .and_then(|folders| {
            open.with_keychain(app, |store| name_in(store, &folders, profile_id, address))
                .ok()
        })
        .unwrap_or_else(|| record_name(profile_id))
}
