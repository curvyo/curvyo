//! What a whole configuration may change of a machine only from the connector's host: the settings
//! locks (ADR xw54 decision 6) and the fixed-machine mark (`specs/crx6` slice 2, ADR crx6 C10).

use std::collections::BTreeMap;

use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ErrorCode, FIXED_REASON, LockChange, LockEntry, Role,
    SettingKey, identity_change, lock_change,
};

use super::change_rules::pairs;
use super::setup::error;
use crate::hub::{Origin, Refused};

/// A configuration changes the locks only as `lock` and `unlock` would (ADR xw54 decision 6): an
/// added or changed entry needs `curvyoctl`, a removed one `curvyoctl` on the host.
pub(super) fn check_locks(
    old: Option<&ConnectorConfig>,
    new: &ConnectorConfig,
    role: Option<Role>,
    origin: Origin,
) -> Result<(), Refused> {
    let none = BTreeMap::new();
    for (was, is) in pairs(old, new) {
        check_machine_locks(was.map_or(&none, |m| &m.locks), &is.locks, role, origin)?;
    }
    Ok(())
}

fn check_machine_locks(
    old: &BTreeMap<SettingKey, LockEntry>,
    new: &BTreeMap<SettingKey, LockEntry>,
    role: Option<Role>,
    origin: Origin,
) -> Result<(), Refused> {
    let added = new.iter().any(|(key, entry)| old.get(key) != Some(entry));
    let removed = old.keys().any(|key| !new.contains_key(key));
    for (needed, change) in [(added, LockChange::Add), (removed, LockChange::Remove)] {
        if needed {
            lock_change(change, role, origin.kind, origin.local).map_err(|code| match code {
                ErrorCode::UnlockLocalOnly => {
                    error(code, "Locks are lifted only on the connector's host.")
                }
                ErrorCode::LockedAtConnector => error(
                    code,
                    "Locks are set and lifted at the connector, not from the app.",
                ),
                _ => Refused::fixed(code),
            })?;
        }
    }
    Ok(())
}

/// Checks the mark of every machine against a change: setting or lifting it follows the lifting
/// rule of a setting lock (a member `OwnerRequired`, an app `LockedAtConnector`, `curvyoctl` of
/// another computer `UnlockLocalOnly`); a change of what the machine is, while it stays fixed, is
/// `InvalidConfig` naming the field, and so is a file without the fixed machine. `old` is the held configuration, `None` for a first one.
pub(super) fn check_fixed(
    old: Option<&ConnectorConfig>,
    new: &ConnectorConfig,
    role: Option<Role>,
    origin: Origin,
) -> Result<(), Refused> {
    for (was, is) in pairs(old, new) {
        check_machine_fixed(was, is, role, origin)?;
    }
    let fixed = old.iter().flat_map(|c| &c.machines).filter(|m| m.fixed);
    for was in fixed {
        if new.machines.iter().all(|m| m.id != was.id) {
            return Err(error(
                ErrorCode::InvalidConfig,
                format!("machines: {FIXED_REASON}"),
            ));
        }
    }
    Ok(())
}

fn check_machine_fixed(
    was: Option<&ConnectorMachine>,
    is: &ConnectorMachine,
    role: Option<Role>,
    origin: Origin,
) -> Result<(), Refused> {
    if was.is_some_and(|was| was.fixed) != is.fixed {
        return lock_change(LockChange::Remove, role, origin.kind, origin.local).map_err(|code| {
            match code {
                ErrorCode::UnlockLocalOnly => error(
                    code,
                    "The fixed mark is set and lifted only on the connector's host: run `curvyoctl fixed` there, or edit `connector.toml`.",
                ),
                ErrorCode::LockedAtConnector => error(
                    code,
                    "The fixed mark is set and lifted at the connector, not from the app.",
                ),
                _ => Refused::fixed(code),
            }
        });
    }
    if let Some(was) = was.filter(|was| was.fixed)
        && let Some(field) = identity_change(was, is)
    {
        return Err(error(
            ErrorCode::InvalidConfig,
            format!("{field}: {FIXED_REASON}"),
        ));
    }
    Ok(())
}
