//! The rule of a settings lock (ADR xw54): who may set or lift one, as a pure table.
//!
//! A lock is held at the connector per `$` key. It protects a set-up value against an accident
//! of an owner and against the app; it is not a safety device (`docs/guides/connector-settings.md`).

use core::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::admin::Role;
use crate::message::ErrorCode;
use crate::settings_table::SettingKey;

/// The `software` of `Hello` that marks the command-line client; every other name is an app.
pub const CTL_SOFTWARE: &str = "curvyoctl";
/// The `software` of `Hello` the input hook program sends (ADR 2sak); the connector does not
/// believe it, a hook is the client whose record says so.
pub const HOOK_SOFTWARE: &str = "curvyo-hook";
/// The `software` of `Hello` the desktop app and the web app send.
pub const APP_SOFTWARE: &str = "curvyo-app";
/// The most locks one connector holds.
pub const MAX_LOCKS: usize = 1_000;
/// The longest `by` of a lock, in characters.
pub const MAX_LOCK_BY: usize = 64;
/// The longest `at` of a lock, in characters.
pub const MAX_LOCK_AT: usize = 40;

/// What kind of client greeted, as `Hello.software` says (self-declared: it guards against the
/// app's mistakes, not against a hostile program).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientKind {
    /// The Curvyo app, or any client that is not `curvyoctl`.
    App,
    /// `curvyoctl`.
    Ctl,
    /// An input hook of the connector (ADR 2sak): known by its client record, never by `Hello`.
    Hook,
}

impl ClientKind {
    /// The kind a `Hello.software` names.
    #[must_use]
    pub fn from_software(software: &str) -> Self {
        if software == CTL_SOFTWARE {
            Self::Ctl
        } else {
            Self::App
        }
    }

    /// What this kind sends as `Hello.software`.
    #[must_use]
    pub const fn software(self) -> &'static str {
        match self {
            Self::App => APP_SOFTWARE,
            Self::Ctl => CTL_SOFTWARE,
            Self::Hook => HOOK_SOFTWARE,
        }
    }
}

/// Setting or lifting a lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockChange {
    /// Locking a key.
    Add,
    /// Lifting a lock.
    Remove,
}

/// One entry of `[locks]` in `connector.toml`: who set it and when, both optional so a hand
/// written `{}` is valid.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockEntry {
    /// The owner (client name) who set it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// When, as `YYYY-MM-DDTHH:MM:SSZ`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// One lock as the connector reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingLock {
    /// The locked setting.
    pub key: SettingKey,
    /// Who set it; left out for a hand edit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// When; left out for a hand edit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// Whether `change` is taken from this caller. `role` is `None` where there are no roles
/// (foreground mode). `local` is [`is_host_local`] of the connection.
///
/// # Errors
/// `OwnerRequired` for a member, `LockedAtConnector` for an app (setting and lifting alike),
/// `UnlockLocalOnly` for lifting from a connection that is not local.
pub fn lock_change(
    change: LockChange,
    role: Option<Role>,
    kind: ClientKind,
    local: bool,
) -> Result<(), ErrorCode> {
    if role == Some(Role::Member) {
        return Err(ErrorCode::OwnerRequired);
    }
    if matches!(kind, ClientKind::App | ClientKind::Hook) {
        return Err(ErrorCode::LockedAtConnector);
    }
    match change {
        LockChange::Add => Ok(()),
        LockChange::Remove if local => Ok(()),
        LockChange::Remove => Err(ErrorCode::UnlockLocalOnly),
    }
}

/// What a call of `ArmJog`, `DisarmJog` or `GetJogArm` does (ADR 2sak decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmChange {
    /// Arming the connector's input hook.
    Arm,
    /// Disarming it.
    Disarm,
    /// Asking whether it is armed.
    Status,
}

/// Whether `change` is taken from this caller. Arming needs `curvyoctl` on the connector's own
/// host (physical presence at the machine); disarming and asking are any owner's.
///
/// # Errors
/// `OwnerRequired` for a member, `ArmLocalOnly` for arming from the app, a hook, or another computer.
pub fn arm_change(
    change: ArmChange,
    role: Option<Role>,
    kind: ClientKind,
    local: bool,
) -> Result<(), ErrorCode> {
    if role == Some(Role::Member) {
        return Err(ErrorCode::OwnerRequired);
    }
    match change {
        ArmChange::Arm if kind != ClientKind::Ctl || !local => Err(ErrorCode::ArmLocalOnly),
        ArmChange::Arm | ArmChange::Disarm | ArmChange::Status => Ok(()),
    }
}

/// Whether a connection comes from the connector's own host: its peer is a loopback address, or
/// the very address the connection arrived at (the host dialled its own LAN address). A peer on
/// another computer cannot use the destination address as its source.
#[must_use]
pub fn is_host_local(peer: IpAddr, arrived_at: IpAddr) -> bool {
    let (peer, arrived_at) = (plain(peer), plain(arrived_at));
    peer.is_loopback() || peer == arrived_at
}

/// An IPv4-mapped IPv6 address as the IPv4 address it carries.
fn plain(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 @ IpAddr::V4(_) => v4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn the_rule_is_one_table() {
        use ClientKind::{App, Ctl};
        use LockChange::{Add, Remove};
        let owner = Some(Role::Owner);
        let cases = [
            (Add, owner, Ctl, false, Ok(())),
            (Add, owner, Ctl, true, Ok(())),
            (Add, None, Ctl, false, Ok(())),
            (Remove, owner, Ctl, true, Ok(())),
            (Remove, None, Ctl, true, Ok(())),
            (Remove, owner, Ctl, false, Err(ErrorCode::UnlockLocalOnly)),
            (Add, owner, App, true, Err(ErrorCode::LockedAtConnector)),
            (Remove, owner, App, true, Err(ErrorCode::LockedAtConnector)),
            (Remove, owner, App, false, Err(ErrorCode::LockedAtConnector)),
            (
                Add,
                Some(Role::Member),
                Ctl,
                true,
                Err(ErrorCode::OwnerRequired),
            ),
            (
                Remove,
                Some(Role::Member),
                App,
                true,
                Err(ErrorCode::OwnerRequired),
            ),
        ];
        for (change, role, kind, local, expected) in cases {
            assert_eq!(
                lock_change(change, role, kind, local),
                expected,
                "{change:?} {role:?} {kind:?} local={local}"
            );
        }
    }

    /// S6-C7: arming needs `curvyoctl` on the host; disarm and status are any owner's; a member
    /// is refused first; a hook is never `Ctl`, so it cannot arm whatever it greeted with.
    #[test]
    fn s6_c07_arm_change_table() {
        use ArmChange::{Arm, Disarm, Status};
        use ClientKind::{App, Ctl, Hook};
        let (owner, member) = (Some(Role::Owner), Some(Role::Member));
        let cases = [
            (Arm, owner, Ctl, true, Ok(())),
            (Arm, None, Ctl, true, Ok(())),
            (Arm, owner, Ctl, false, Err(ErrorCode::ArmLocalOnly)),
            (Arm, owner, App, true, Err(ErrorCode::ArmLocalOnly)),
            (Arm, owner, Hook, true, Err(ErrorCode::ArmLocalOnly)),
            (Arm, member, Ctl, true, Err(ErrorCode::OwnerRequired)),
            (Disarm, owner, App, false, Ok(())),
            (Disarm, owner, Hook, true, Ok(())),
            (Disarm, member, Ctl, true, Err(ErrorCode::OwnerRequired)),
            (Status, owner, App, false, Ok(())),
            (Status, owner, Ctl, false, Ok(())),
            (Status, member, App, true, Err(ErrorCode::OwnerRequired)),
        ];
        for (change, role, kind, local, expected) in cases {
            assert_eq!(
                arm_change(change, role, kind, local),
                expected,
                "{change:?} {role:?} {kind:?} local={local}"
            );
        }
        assert_eq!(
            lock_change(LockChange::Add, owner, Hook, true),
            Err(ErrorCode::LockedAtConnector)
        );
    }

    #[test]
    fn local_is_loopback_or_the_address_arrived_at() {
        let arrived = ip("192.168.1.20");
        assert!(is_host_local(ip("127.0.0.1"), arrived));
        assert!(is_host_local(ip("127.0.0.7"), arrived));
        assert!(is_host_local(ip("::1"), arrived));
        assert!(is_host_local(ip("::ffff:127.0.0.1"), arrived));
        assert!(is_host_local(ip("192.168.1.20"), arrived));
        assert!(is_host_local(ip("::ffff:192.168.1.20"), arrived));
        assert!(!is_host_local(ip("192.168.1.21"), arrived));
        assert!(!is_host_local(ip("10.0.0.1"), arrived));
        assert!(!is_host_local(ip("fd00::1"), arrived));
    }

    #[test]
    fn only_the_exact_name_is_the_command_line_client() {
        assert_eq!(ClientKind::from_software("curvyoctl"), ClientKind::Ctl);
        for other in ["curvyo-app", "curvyoctl2", "", "CURVYOCTL"] {
            assert_eq!(ClientKind::from_software(other), ClientKind::App, "{other}");
        }
        for kind in [ClientKind::App, ClientKind::Ctl] {
            assert_eq!(ClientKind::from_software(kind.software()), kind);
        }
        // A hook's `Hello` proves nothing: the connector reads the kind from the client record.
        assert_eq!(
            ClientKind::from_software(ClientKind::Hook.software()),
            ClientKind::App
        );
    }
}
