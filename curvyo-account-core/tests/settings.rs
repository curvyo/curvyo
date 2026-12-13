//! The instance settings (plan task Q2): defaults and what a valid change is.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::{
    Bytes, InstanceSettings, QUOTA_MIN, ROOM_QUOTA_DEFAULT, SettingKey, SettingsError,
};

#[test]
fn the_defaults_are_two_decimal_gigabytes_and_no_total() {
    let settings = InstanceSettings::default();
    assert_eq!(settings.room_quota, Bytes(2_000_000_000));
    assert_eq!(settings.room_quota, ROOM_QUOTA_DEFAULT);
    assert_eq!(settings.total_quota, None);
    assert_eq!(QUOTA_MIN, Bytes(1_000_000));
    settings.validate().unwrap();
}

#[test]
fn a_setting_changes_one_value_and_leaves_the_original() {
    let settings = InstanceSettings::default();
    let room = settings
        .with(SettingKey::RoomQuota, Some(Bytes(QUOTA_MIN.0)))
        .unwrap();
    assert_eq!(room.room_quota, QUOTA_MIN, "exactly the minimum is allowed");
    assert_eq!(room.total_quota, None);
    let total = settings
        .with(SettingKey::TotalQuota, Some(Bytes(50_000_000_000)))
        .unwrap();
    assert_eq!(total.total_quota, Some(Bytes(50_000_000_000)));
    assert_eq!(total.room_quota, ROOM_QUOTA_DEFAULT);
    assert_eq!(
        total.with(SettingKey::TotalQuota, None).unwrap(),
        settings,
        "off"
    );
    assert_eq!(settings, InstanceSettings::default());
}

#[test]
fn a_quota_below_the_minimum_or_an_unset_room_quota_is_refused() {
    let settings = InstanceSettings::default();
    for key in [SettingKey::RoomQuota, SettingKey::TotalQuota] {
        assert_eq!(
            settings.with(key, Some(Bytes(QUOTA_MIN.0 - 1))),
            Err(SettingsError::QuotaTooSmall)
        );
    }
    assert_eq!(
        settings.with(SettingKey::RoomQuota, None),
        Err(SettingsError::RoomQuotaUnset)
    );
}
