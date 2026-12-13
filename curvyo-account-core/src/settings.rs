//! The instance settings the admin sets (ADR k68q note 2026-12-13): the room quota and the
//! instance total, their defaults and what a valid value is.

use serde::Deserialize;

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

/// What the admin may change in a4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKey {
    /// The most one room may store.
    RoomQuota,
    /// The most every room together may store.
    TotalQuota,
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
}

/// The instance's settings: the room quota (always set) and the total (`None` is unset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstanceSettings {
    /// The most one room may store.
    pub room_quota: Bytes,
    /// The most every room together may store.
    #[serde(deserialize_with = "present")]
    pub total_quota: Option<Bytes>,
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
        }
    }
}

impl InstanceSettings {
    /// Whether every set quota is at least [`QUOTA_MIN`].
    ///
    /// # Errors
    /// [`SettingsError::QuotaTooSmall`].
    pub fn validate(&self) -> Result<(), SettingsError> {
        let small = |b: Bytes| b < QUOTA_MIN;
        if small(self.room_quota) || self.total_quota.is_some_and(small) {
            return Err(SettingsError::QuotaTooSmall);
        }
        Ok(())
    }

    /// The settings with `key` set to `value` (`None` unsets), leaving `self` as it was.
    ///
    /// # Errors
    /// [`SettingsError::RoomQuotaUnset`] for the room quota without a value;
    /// [`SettingsError::QuotaTooSmall`] below [`QUOTA_MIN`].
    pub fn with(&self, key: SettingKey, value: Option<Bytes>) -> Result<Self, SettingsError> {
        let mut next = *self;
        match key {
            SettingKey::RoomQuota => {
                next.room_quota = value.ok_or(SettingsError::RoomQuotaUnset)?;
            }
            SettingKey::TotalQuota => next.total_quota = value,
        }
        next.validate()?;
        Ok(next)
    }
}
