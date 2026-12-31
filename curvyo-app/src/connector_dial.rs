//! The one way the app opens a connection to a paired connector: one login at a time per
//! connector, then the machine the profile holds (`specs/0177` MM12, MM13).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use curvyo_connector_core::{MachineId, Message};
use curvyo_connector_io::client::{
    CONNECT_TIMEOUT, ClientError, Connection, DEFAULT_PORT, open_listed,
};
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::spki::SpkiHash;
use tauri::{AppHandle, Manager};

use crate::connector::{ConnectorState, load_record};
use crate::connector_link::LinkError;
use crate::connector_token::{Keep, keep_renewed, keeper};
use crate::device_keys::OpenStore;

/// The pause before a dial the connector closed for its limit per address is tried again.
const AGAIN: Duration = Duration::from_millis(200);

/// One gate per connector, by its key: a login holds it until its renewed token is stored.
#[derive(Default)]
pub(crate) struct Gates(Mutex<HashMap<SpkiHash, Arc<Mutex<()>>>>);

impl Gates {
    fn of(&self, connector: SpkiHash) -> Arc<Mutex<()>> {
        let mut gates = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(gates.entry(connector).or_default())
    }
}

/// Whether a login waits for its turn. Stop and Pause do not: a machine must stop while another
/// profile waits for the connector to answer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Turn {
    Wait,
    AtOnce,
}

/// Where a connector is dialled and where its pairing is kept.
#[derive(Clone, Copy)]
pub(crate) struct Route<'a> {
    pub(crate) address: &'a str,
    /// What an address without a port means.
    pub(crate) default_port: u16,
    /// The pairing as stored now; `None` once it is gone.
    pub(crate) stored: &'a dyn Fn() -> Option<PairingRecord>,
    /// Keeps a renewed pairing.
    pub(crate) keep: Keep<'a>,
}

impl Route<'_> {
    /// A connection that is logged in and has the connector's machines, with none picked.
    ///
    /// # Errors
    /// [`ClientError`]; `NoLongerPaired` too when the pairing was forgotten meanwhile.
    pub(crate) fn log_in(&self, gates: &Gates, turn: Turn) -> Result<Connection, ClientError> {
        let first = (self.stored)().ok_or(ClientError::NoLongerPaired)?;
        if turn == Turn::AtOnce {
            return self.dial(first);
        }
        let gate = gates.of(first.spki);
        let _held = gate.lock().unwrap_or_else(PoisonError::into_inner);
        // Read again: whoever held the gate may have stored a successor.
        self.dial((self.stored)().ok_or(ClientError::NoLongerPaired)?)
    }

    fn dial(&self, mut record: PairingRecord) -> Result<Connection, ClientError> {
        let until = Instant::now() + CONNECT_TIMEOUT;
        let mut read_again = false;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let opened = open_listed(
                self.address,
                self.default_port,
                record.spki,
                &record.token,
                left,
            );
            match opened {
                Ok(mut connection) => {
                    keep_renewed(&record, &mut connection, self.keep);
                    return Ok(connection);
                }
                Err(ClientError::Closed(_)) if Instant::now() + AGAIN < until => {
                    std::thread::sleep(AGAIN);
                }
                // A login beside this one used the successor first: the stored token is newer.
                Err(ClientError::NoLongerPaired) if !read_again => {
                    let now = (self.stored)().ok_or(ClientError::NoLongerPaired)?;
                    if now.token.sha256_hex() == record.token.sha256_hex() {
                        return Err(ClientError::NoLongerPaired);
                    }
                    read_again = true;
                    record = now;
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// [`Self::log_in`], then `machine` with its first `Status`.
    ///
    /// # Errors
    /// As [`Self::log_in`]; [`ClientError::NoMachinePicked`] without a dial,
    /// [`ClientError::MachineRemoved`] when the connector does not list it.
    pub(crate) fn open(
        &self,
        gates: &Gates,
        turn: Turn,
        machine: Option<MachineId>,
    ) -> Result<(Connection, Message), ClientError> {
        let machine = machine.ok_or(ClientError::NoMachinePicked)?;
        let mut connection = self.log_in(gates, turn)?;
        let status = connection.pick(machine, Instant::now() + CONNECT_TIMEOUT)?;
        Ok((connection, status))
    }
}

/// The profile a command is for, as the page names it: its id, its connector's address and the
/// id of its machine there.
pub(crate) type Profile<'a> = (&'a str, &'a str, Option<&'a str>);

/// The machine id of a profile's record; a text that is none counts as not picked.
pub(crate) fn machine_of(id: Option<&str>) -> Option<MachineId> {
    id.and_then(|id| id.parse().ok())
}

/// Calls `use_route` with the route of `profile`.
///
/// # Errors
/// [`LinkError`]: no pairing or no store, before anything is dialled.
pub(crate) fn with_route<T>(
    app: &AppHandle,
    open: &OpenStore,
    (profile_id, address, _): Profile<'_>,
    use_route: impl FnOnce(&Route<'_>, &Gates) -> T,
) -> Result<T, LinkError> {
    load_record(app, open, profile_id, address)?;
    let route = Route {
        address,
        default_port: DEFAULT_PORT,
        stored: &|| load_record(app, open, profile_id, address).ok(),
        keep: &keeper(app, open, profile_id, address),
    };
    Ok(use_route(&route, &app.state::<ConnectorState>().gates))
}

/// A connection to the machine of `profile`, with its `Status`.
///
/// # Errors
/// [`LinkError`].
pub(crate) fn open_machine(
    app: &AppHandle,
    open: &OpenStore,
    profile: Profile<'_>,
    turn: Turn,
) -> Result<(Connection, Message), LinkError> {
    let machine = machine_of(profile.2);
    with_route(app, open, profile, |route, gates| {
        route.open(gates, turn, machine)
    })?
    .map_err(LinkError::from)
}

/// A connection to the connector of `profile` for what concerns the connector itself; it speaks
/// to the profile's machine when that is listed.
///
/// # Errors
/// [`LinkError`].
pub(crate) fn open_connector(
    app: &AppHandle,
    open: &OpenStore,
    profile: Profile<'_>,
) -> Result<Connection, LinkError> {
    let mut connection = with_route(app, open, profile, |route, gates| {
        route.log_in(gates, Turn::Wait)
    })??;
    if let Some(machine) = machine_of(profile.2) {
        // A removed machine leaves the connection without one, which is what the caller shows.
        let _ = connection.aim(machine);
    }
    Ok(connection)
}

/// Connections of a test that has a pairing in hand, without a store.
#[cfg(test)]
pub(crate) mod test_links {
    use super::*;

    /// Logged in, no machine picked.
    pub(crate) fn logged_in(
        address: &str,
        default_port: u16,
        record: &PairingRecord,
        keep: Keep<'_>,
    ) -> Result<Connection, ClientError> {
        let route = Route {
            address,
            default_port,
            stored: &|| PairingRecord::from_bytes(&record.to_bytes()).ok(),
            keep,
        };
        route.log_in(&Gates::default(), Turn::Wait)
    }

    /// On the connector's first machine.
    pub(crate) fn first_machine(
        address: &str,
        default_port: u16,
        record: &PairingRecord,
    ) -> Result<(Connection, Message), ClientError> {
        let mut connection = logged_in(address, default_port, record, &|_| {})?;
        let first = connection.machines[0].id;
        let status = connection.pick(first, Instant::now() + CONNECT_TIMEOUT)?;
        Ok((connection, status))
    }
}

#[cfg(test)]
#[path = "connector_dial_tests.rs"]
pub(crate) mod tests;
