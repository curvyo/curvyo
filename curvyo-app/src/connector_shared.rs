//! One pairing for every profile on a connector (`specs/0177` criterion 40): each profile keeps
//! its own copy of the record, and the copies of one pairing change together.

use std::path::Path;

use curvyo_connector_core::same_connector;
use curvyo_connector_io::record::PairingRecord;
use curvyo_storage_io::{CredentialError, CredentialStore};

use crate::connector::record_name;
use crate::connector_own::THIS_COMPUTER;

/// The profile named where the connector on this computer is dialled for no profile: none has this
/// id, so only the app's own pairing for this computer is ever used.
pub(crate) const NO_PROFILE: &str = "00000000-0000-4000-8000-000000000000";

/// The profiles in `machines`: id and connector address.
fn profiles(machines: &Path) -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(machines) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let id = curvyo_laser_core::record_id(entry.file_name().to_str()?)?.to_owned();
            let text = std::fs::read(entry.path()).ok()?;
            let record: serde_json::Value = serde_json::from_slice(&text).ok()?;
            let address = record["connection"]["connector_address"].as_str()?;
            Some((id, address.to_owned()))
        })
        .collect()
}

/// The record kept under `name`; none when it is missing or unreadable.
pub(crate) fn stored(store: &CredentialStore, name: &str) -> Option<PairingRecord> {
    PairingRecord::from_bytes(&store.get(name).ok()??).ok()
}

/// The pairing another profile at `address` has, kept for `profile_id` too, so it asks for no
/// second code. The pinned key protects a wrong guess: a connector with another key gets no
/// token. Nothing is adopted for [`NO_PROFILE`]: a copy under its name would be no profile's, so
/// neither a renewed token nor Forget pairing would reach it.
pub(crate) fn adopt(
    store: &CredentialStore,
    machines: &Path,
    profile_id: &str,
    address: &str,
) -> Option<PairingRecord> {
    if profile_id == NO_PROFILE {
        return None;
    }
    let record = profiles(machines)
        .into_iter()
        .filter(|(id, at)| id != profile_id && same_connector(at, address))
        .find_map(|(id, _)| stored(store, &record_name(&id)))?;
    if let Err(e) = store.set(&record_name(profile_id), &record.to_bytes()) {
        eprintln!("curvyo connector: the shared pairing was not stored: {e}");
    }
    Some(record)
}

/// The other profiles whose record passes `same`.
fn others<'a>(
    store: &'a CredentialStore,
    machines: &Path,
    name: &'a str,
    same: impl Fn(&PairingRecord) -> bool + 'a,
) -> impl Iterator<Item = String> + 'a {
    profiles(machines)
        .into_iter()
        .map(|(id, _)| record_name(&id))
        .filter(move |other| other != name && stored(store, other).is_some_and(|r| same(&r)))
}

/// Keeps `record` under `name` and in every copy of the pairing that was there: a renewed token,
/// a rotated key, a new connector name.
///
/// # Errors
/// [`CredentialError`] of the record itself.
pub(crate) fn keep(
    store: &CredentialStore,
    machines: &Path,
    name: &str,
    record: &PairingRecord,
) -> Result<(), CredentialError> {
    let before = stored(store, name).map(|old| old.token.sha256_hex());
    store.set(name, &record.to_bytes())?;
    let Some(before) = before.filter(|_| name != THIS_COMPUTER) else {
        return Ok(());
    };
    let copies: Vec<_> =
        others(store, machines, name, |r| r.token.sha256_hex() == before).collect();
    for copy in copies {
        store.set(&copy, &record.to_bytes())?;
    }
    Ok(())
}

/// Forgets the pairing of `profile_id` and its copies: every profile on that connector then
/// needs a new code. This computer's connector keeps its own (`specs/crx6`).
///
/// # Errors
/// [`CredentialError`].
pub(crate) fn forget(
    store: &CredentialStore,
    machines: &Path,
    profile_id: &str,
) -> Result<(), CredentialError> {
    let name = record_name(profile_id);
    if let Some(record) = stored(store, &name) {
        let copies: Vec<_> = others(store, machines, &name, |r| r.spki == record.spki).collect();
        for copy in copies {
            store.remove(&copy)?;
        }
    }
    store.remove(&name)
}

#[cfg(test)]
#[path = "connector_shared_tests.rs"]
mod tests;
