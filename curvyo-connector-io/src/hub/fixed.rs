//! The hub's check of a configuration change against the fixed-machine mark (`specs/crx6` slice 2,
//! ADR crx6 C10).

use curvyo_connector_core::{
    ConnectorConfig, ErrorCode, FIXED_REASON, LockChange, Role, identity_change, lock_change,
};

use super::{Origin, Refused};

/// Checks the mark against a change: setting or lifting it follows the lifting rule of a setting
/// lock (a member `OwnerRequired`, an app `LockedAtConnector`, `curvyoctl` of another computer
/// `UnlockLocalOnly`); a change of what the machine is, while it stays fixed, is `InvalidConfig`
/// naming the field. `old` is the held configuration, `None` for a first one.
pub(super) fn check_fixed(
    old: Option<&ConnectorConfig>,
    new: &ConnectorConfig,
    role: Option<Role>,
    origin: Origin,
) -> Result<(), Refused> {
    let was = old.is_some_and(|old| old.fixed);
    if was != new.fixed {
        return lock_change(LockChange::Remove, role, origin.kind, origin.local).map_err(|code| {
            let text = match code {
                ErrorCode::UnlockLocalOnly => {
                    "The fixed mark is set and lifted only on the connector's host: run `curvyoctl fixed` there, or edit `connector.toml`."
                        .to_owned()
                }
                ErrorCode::LockedAtConnector => {
                    "The fixed mark is set and lifted at the connector, not from the app."
                        .to_owned()
                }
                _ => Refused::fixed(code).text,
            };
            Refused { code, text }
        });
    }
    if let Some(old) = old.filter(|old| old.fixed)
        && let Some(field) = identity_change(old, new)
    {
        return Err(Refused {
            code: ErrorCode::InvalidConfig,
            text: format!("{field}: {FIXED_REASON}"),
        });
    }
    Ok(())
}
