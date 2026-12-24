//! The login rule the relay is given, built from the instance settings and the accounts: whether a
//! login is required and until when it is not asked of existing rooms, which accounts may act, and
//! each account's quota (ADR zway and k68q notes 2026-12-14).
//!
//! A pure function of values: the accounts task calls it at each change and hands the result to the
//! hub, which never asks the task for anything.

use std::collections::BTreeMap;

use curvyo_account_core::{AccountId, AccountStatus, Accounts, Effective, InstanceSettings};
use curvyo_sync_core::{Bytes, Gate, Login, Millis, Owner};

/// The relay's name for an account.
pub(crate) fn owner_of(account: AccountId) -> Owner {
    Owner(account.0)
}

/// The account behind the relay's name.
pub(crate) fn account_of(owner: Owner) -> AccountId {
    AccountId(owner.0)
}

/// The gate: `Required` with the grace's end while the login in force is required (a stored
/// `required` that is forced off for want of a provider or an `https` address is open), and the
/// accounts that are enabled, deleting and their display names (none while the login in force is
/// `off`, so a machine room's `Owner` frame names nobody then).
pub(crate) fn gate_of(
    effective: Effective,
    settings: &InstanceSettings,
    accounts: &Accounts,
) -> Gate {
    let login = if effective.login == curvyo_account_core::Login::Required {
        // A required login without its end reads as no grace at all (the file's reader refuses
        // that state, so this is only a guard).
        let end = settings.grace_end.map_or(0, |end| end.0);
        Login::Required {
            grace_end: Millis(end.saturating_mul(1_000)),
        }
    } else {
        Login::Open
    };
    Gate {
        login,
        enabled: accounts
            .iter()
            .filter(|a| a.enabled())
            .map(|a| owner_of(a.id))
            .collect(),
        deleting: accounts
            .iter()
            .filter(|a| a.status == AccountStatus::Deleting)
            .map(|a| owner_of(a.id))
            .collect(),
        names: if effective.login == curvyo_account_core::Login::Off {
            BTreeMap::new()
        } else {
            accounts
                .iter()
                .map(|a| (owner_of(a.id), a.display_name.clone()))
                .collect()
        },
    }
}

/// The most each account's linked rooms store together; an account without a quota is not listed.
pub(crate) fn owner_quotas(accounts: &Accounts) -> BTreeMap<Owner, Bytes> {
    accounts
        .iter()
        .filter_map(|a| a.quota.map(|q| (owner_of(a.id), Bytes(q.0))))
        .collect()
}

#[cfg(test)]
mod tests {
    use curvyo_account_core::{
        Account, AccountStatus, Bytes as Amount, Day, Login as Setting, ProviderId, UnixTime,
        effective_login,
    };

    use super::*;

    fn account(n: u8, status: AccountStatus, quota: Option<Amount>) -> Account {
        Account {
            id: AccountId([n; 16]),
            provider: ProviderId::new("kc").unwrap(),
            issuer: "https://id.example.org".to_owned(),
            subject: format!("s{n}"),
            display_name: "n".to_owned(),
            created: Day::parse("2026-12-14").unwrap(),
            last_sign_in: Day::parse("2026-12-14").unwrap(),
            quota,
            status,
        }
    }

    #[test]
    fn only_enabled_accounts_may_act_and_only_quotas_that_are_set_are_listed() {
        let mut accounts = Accounts::default();
        accounts
            .insert(account(1, AccountStatus::Enabled, Some(Amount(5_000_000))))
            .unwrap();
        accounts
            .insert(account(2, AccountStatus::Disabled, None))
            .unwrap();
        accounts
            .insert(account(3, AccountStatus::Deleting, None))
            .unwrap();
        let settings = InstanceSettings {
            login: Setting::Required,
            grace_end: Some(UnixTime(1_800_000_000)),
            ..InstanceSettings::default()
        };
        let effective = effective_login(settings.login, 1, true);
        let gate = gate_of(effective, &settings, &accounts);
        assert_eq!(
            gate.login,
            Login::Required {
                grace_end: Millis(1_800_000_000_000)
            }
        );
        // The names of a machine room's `Owner` frame; none while the login is off.
        assert_eq!(gate.names.len(), 3);
        assert_eq!(gate.names[&Owner([1; 16])], "n");
        let off = effective_login(Setting::Off, 1, true);
        assert!(gate_of(off, &settings, &accounts).names.is_empty());
        assert_eq!(
            gate.deleting.into_iter().collect::<Vec<_>>(),
            [Owner([3; 16])],
            "only a deleting account is told apart from a disabled one"
        );
        assert_eq!(
            gate.enabled.into_iter().collect::<Vec<_>>(),
            [Owner([1; 16])]
        );
        assert_eq!(
            owner_quotas(&accounts).into_iter().collect::<Vec<_>>(),
            [(Owner([1; 16]), Bytes(5_000_000))]
        );
    }

    #[test]
    fn a_required_login_that_is_forced_off_is_open() {
        let settings = InstanceSettings {
            login: Setting::Required,
            grace_end: Some(UnixTime(5)),
            ..InstanceSettings::default()
        };
        let forced_off = effective_login(settings.login, 0, true);
        assert_eq!(
            gate_of(forced_off, &settings, &Accounts::default()).login,
            Login::Open
        );
    }
}
