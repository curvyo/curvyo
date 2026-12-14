//! The instance settings the admin sets (ADR k68q notes 2026-12-13 and 2026-12-14): the quotas,
//! the login switch with its grace period and first-login account creation, their defaults and
//! what a valid value is.

use serde::Deserialize;

use crate::time::{Day, Seconds, UnixTime};

/// A number of bytes, in the decimal units of the admin's texts (1 GB is 1,000,000,000).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(transparent)]
pub struct Bytes(pub u64);

/// The room quota of a fresh instance: 2 GB (the specification's default, ADR k68q note
/// 2026-12-13).
pub const ROOM_QUOTA_DEFAULT: Bytes = Bytes(2_000_000_000);

/// The smallest quota that may be set, room or total: 1 MB **(Proposal)**, so a typing slip
/// cannot lock every room out.
pub const QUOTA_MIN: Bytes = Bytes(1_000_000);

/// The grace period of a fresh instance: 30 days (ADR zway note 2026-12-14, `Proposal`).
pub const GRACE_DAYS_DEFAULT: u16 = 30;

/// The longest grace period that may be set: a year.
pub const GRACE_DAYS_MAX: u16 = 365;

/// What the admin may change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKey {
    /// The most one room may store.
    RoomQuota,
    /// The most every room together may store.
    TotalQuota,
    /// Whether people may sign in (b1: `off` or `optional`).
    Login,
    /// Whether a person who passes the provider's filters gets an account at the first sign-in.
    CreateOnFirstLogin,
    /// How many days rooms without an account keep syncing once login is required.
    GraceDays,
    /// The first day rooms without an account are refused; only while login is required.
    GraceEnd,
}

impl SettingKey {
    /// The key's name in the admin socket and in the audit log.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::RoomQuota => "room_quota",
            Self::TotalQuota => "total_quota",
            Self::Login => "login",
            Self::CreateOnFirstLogin => "create_on_first_login",
            Self::GraceDays => "grace_days",
            Self::GraceEnd => "grace_end",
        }
    }
}

/// Whether people may sign in, and whether the cloud asks for it. A b1 reader refuses `required`
/// as damaged, so a b1 binary never runs a cloud that requires a login more weakly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Login {
    /// Nobody signs in; no account route exists.
    #[default]
    Off,
    /// People may sign in; nothing requires it.
    Optional,
    /// Every connection needs an account once the grace period ended; a new room needs one at
    /// once.
    Required,
}

impl Login {
    /// The word of the file, the admin socket and the well-known document.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Optional => "optional",
            Self::Required => "required",
        }
    }
}

/// The value of a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingValue {
    /// A quota in bytes; `None` unsets (only the total).
    Quota(Option<Bytes>),
    /// The login switch.
    Login(Login),
    /// A yes or no.
    Flag(bool),
    /// A number of days.
    Days(u16),
    /// A civil day.
    Day(Day),
}

/// Why login is off although the setting says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginOff {
    /// No `[[oidc]]` provider is configured.
    NoProvider,
    /// `public_url` is missing or not `https`.
    NoHttps,
}

impl LoginOff {
    /// The word of the admin socket.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::NoProvider => "no-provider",
            Self::NoHttps => "no-https",
        }
    }
}

/// The login in force: the setting, forced off without a provider or an `https` public URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effective {
    /// What is in force.
    pub login: Login,
    /// Why it is off although the setting asks for more.
    pub off_because: Option<LoginOff>,
}

/// The login in force for `setting`, with `providers` configured and whether `public_url` is
/// `https`. A provider is checked before the address.
#[must_use]
pub fn effective_login(setting: Login, providers: usize, https: bool) -> Effective {
    let off_because = match setting {
        Login::Optional | Login::Required if providers == 0 => Some(LoginOff::NoProvider),
        Login::Optional | Login::Required if !https => Some(LoginOff::NoHttps),
        Login::Off | Login::Optional | Login::Required => None,
    };
    Effective {
        login: if off_because.is_none() {
            setting
        } else {
            Login::Off
        },
        off_because,
    }
}

/// Why a setting is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    /// A quota below [`QUOTA_MIN`].
    #[error("a quota is at least 1000000 bytes")]
    QuotaTooSmall,
    /// The room quota cannot be unset.
    #[error("the room quota is always set")]
    RoomQuotaUnset,
    /// A value of another kind than the key takes.
    #[error("that value does not fit that setting")]
    WrongValue,
    /// A grace period above [`GRACE_DAYS_MAX`].
    #[error("the grace period is at most 365 days")]
    GraceDaysTooLarge,
    /// A grace end set while login is not required.
    #[error("login is not required")]
    NotRequired,
    /// A grace end before today.
    #[error("the date must be today or later")]
    DayInThePast,
    /// A grace end without `required`, or `required` without one (a damaged file).
    #[error("the grace end is set exactly while login is required")]
    GraceMismatch,
}

/// The instance's settings: the room quota (always set), the total (`None` is unset), the login
/// switch, the grace period and first-login account creation (each read with its default when
/// absent, so a file of slice a4 or b1 reads unchanged).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstanceSettings {
    /// The most one room may store.
    pub room_quota: Bytes,
    /// The most every room together may store.
    #[serde(deserialize_with = "present")]
    pub total_quota: Option<Bytes>,
    /// Whether people may sign in.
    #[serde(default)]
    pub login: Login,
    /// The days of the grace period that start when login becomes required.
    #[serde(default = "grace_days_default")]
    pub grace_days: u16,
    /// The first second rooms without an account are refused; set exactly while login is
    /// required.
    #[serde(default)]
    pub grace_end: Option<UnixTime>,
    /// Whether a person who passes the provider's filters gets an account at the first sign-in.
    #[serde(default)]
    pub create_on_first_login: bool,
}

fn grace_days_default() -> u16 {
    GRACE_DAYS_DEFAULT
}

/// A key that must be in the file, `null` meaning unset (an absent key is a damaged file).
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Bytes>, D::Error> {
    Option::<Bytes>::deserialize(d)
}

impl Default for InstanceSettings {
    fn default() -> Self {
        Self {
            room_quota: ROOM_QUOTA_DEFAULT,
            total_quota: None,
            login: Login::Off,
            grace_days: GRACE_DAYS_DEFAULT,
            grace_end: None,
            create_on_first_login: false,
        }
    }
}

impl InstanceSettings {
    /// Whether every set quota is at least [`QUOTA_MIN`], the grace period is within
    /// [`GRACE_DAYS_MAX`] and the grace end is set exactly while login is required.
    ///
    /// # Errors
    /// [`SettingsError::QuotaTooSmall`], [`SettingsError::GraceDaysTooLarge`],
    /// [`SettingsError::GraceMismatch`].
    pub fn validate(&self) -> Result<(), SettingsError> {
        let small = |b: Bytes| b < QUOTA_MIN;
        if small(self.room_quota) || self.total_quota.is_some_and(small) {
            return Err(SettingsError::QuotaTooSmall);
        }
        if self.grace_days > GRACE_DAYS_MAX {
            return Err(SettingsError::GraceDaysTooLarge);
        }
        if (self.login == Login::Required) != self.grace_end.is_some() {
            return Err(SettingsError::GraceMismatch);
        }
        Ok(())
    }

    /// The settings with the quota `key` set to `value` (`None` unsets), leaving `self` as it was.
    ///
    /// # Errors
    /// [`SettingsError::RoomQuotaUnset`] for the room quota without a value;
    /// [`SettingsError::QuotaTooSmall`] below [`QUOTA_MIN`]; [`SettingsError::WrongValue`] for a
    /// key that is not a quota.
    pub fn with(&self, key: SettingKey, value: Option<Bytes>) -> Result<Self, SettingsError> {
        self.set(key, SettingValue::Quota(value), UnixTime(0))
    }

    /// The settings with `key` set to `value` at `now`, leaving `self` as it was. Turning login
    /// to `required` sets the grace end: `now` for a grace of 0 days, else the first 00:00:00 UTC
    /// at or after `now` plus the days; any other login clears it. A running grace is not moved
    /// by `grace_days`.
    ///
    /// # Errors
    /// As [`InstanceSettings::with`]; [`SettingsError::WrongValue`] when `value` is of another
    /// kind than `key` takes; [`SettingsError::GraceDaysTooLarge`]; [`SettingsError::NotRequired`]
    /// and [`SettingsError::DayInThePast`] for a grace end.
    pub fn set(
        &self,
        key: SettingKey,
        value: SettingValue,
        now: UnixTime,
    ) -> Result<Self, SettingsError> {
        let mut next = *self;
        match (key, value) {
            (SettingKey::RoomQuota, SettingValue::Quota(value)) => {
                next.room_quota = value.ok_or(SettingsError::RoomQuotaUnset)?;
            }
            (SettingKey::TotalQuota, SettingValue::Quota(value)) => next.total_quota = value,
            (SettingKey::Login, SettingValue::Login(login)) => {
                next.grace_end = match login {
                    Login::Required if self.login == Login::Required => self.grace_end,
                    Login::Required => Some(grace_end_from(now, self.grace_days)),
                    Login::Off | Login::Optional => None,
                };
                next.login = login;
            }
            (SettingKey::GraceDays, SettingValue::Days(days)) => next.grace_days = days,
            (SettingKey::GraceEnd, SettingValue::Day(day)) => {
                if self.login != Login::Required {
                    return Err(SettingsError::NotRequired);
                }
                if day < now.day() {
                    return Err(SettingsError::DayInThePast);
                }
                next.grace_end = Some(day.start());
            }
            (SettingKey::CreateOnFirstLogin, SettingValue::Flag(flag)) => {
                next.create_on_first_login = flag;
            }
            _ => return Err(SettingsError::WrongValue),
        }
        next.validate()?;
        Ok(next)
    }
}

/// The end of a grace of `days` that starts at `now`.
fn grace_end_from(now: UnixTime, days: u16) -> UnixTime {
    if days == 0 {
        now
    } else {
        now.plus(Seconds(u64::from(days) * 86_400)).ceil_day()
    }
}
