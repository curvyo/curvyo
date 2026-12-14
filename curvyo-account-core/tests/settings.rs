//! The instance settings (plan tasks Q2 and B1.1): defaults, what a valid change is, and the
//! login in force.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::{
    Bytes, InstanceSettings, Login, LoginOff, QUOTA_MIN, ROOM_QUOTA_DEFAULT, SettingKey,
    SettingValue, SettingsError, effective_login,
};

#[test]
fn the_defaults_are_two_decimal_gigabytes_no_total_login_off_and_no_creation() {
    let settings = InstanceSettings::default();
    assert_eq!(settings.room_quota, Bytes(2_000_000_000));
    assert_eq!(settings.room_quota, ROOM_QUOTA_DEFAULT);
    assert_eq!(settings.total_quota, None);
    assert_eq!(settings.login, Login::Off);
    assert!(!settings.create_on_first_login);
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
fn the_login_switch_and_first_login_creation_are_set_by_their_own_values() {
    let settings = InstanceSettings::default();
    let on = settings
        .set(SettingKey::Login, SettingValue::Login(Login::Optional))
        .unwrap();
    assert_eq!(on.login, Login::Optional);
    assert_eq!(on.room_quota, settings.room_quota);
    let creating = on
        .set(SettingKey::CreateOnFirstLogin, SettingValue::Flag(true))
        .unwrap();
    assert!(creating.create_on_first_login);
    assert_eq!(creating.login, Login::Optional);
    assert_eq!(settings, InstanceSettings::default());
    assert_eq!(Login::Off.word(), "off");
    assert_eq!(Login::Optional.word(), "optional");
    assert_eq!(
        SettingKey::CreateOnFirstLogin.word(),
        "create_on_first_login"
    );
}

#[test]
fn a_value_of_another_kind_than_the_key_is_refused() {
    let settings = InstanceSettings::default();
    for (key, value) in [
        (SettingKey::Login, SettingValue::Flag(true)),
        (SettingKey::Login, SettingValue::Quota(None)),
        (
            SettingKey::CreateOnFirstLogin,
            SettingValue::Login(Login::Off),
        ),
        (SettingKey::RoomQuota, SettingValue::Login(Login::Off)),
        (SettingKey::TotalQuota, SettingValue::Flag(false)),
    ] {
        assert_eq!(settings.set(key, value), Err(SettingsError::WrongValue));
    }
    assert_eq!(
        settings.with(SettingKey::Login, None),
        Err(SettingsError::WrongValue)
    );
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

/// ADR k68q decision 1: the effective login is the setting, forced off without a provider or an
/// https public URL; a missing provider is named before the address (criterion 110).
#[test]
fn the_effective_login_is_forced_off_without_a_provider_or_https() {
    let on = |providers, https| effective_login(Login::Optional, providers, https);
    assert_eq!(on(1, true).login, Login::Optional);
    assert_eq!(on(1, true).off_because, None);
    assert_eq!(on(0, true).login, Login::Off);
    assert_eq!(on(0, true).off_because, Some(LoginOff::NoProvider));
    assert_eq!(on(2, false).login, Login::Off);
    assert_eq!(on(2, false).off_because, Some(LoginOff::NoHttps));
    assert_eq!(on(0, false).off_because, Some(LoginOff::NoProvider));
    let off = effective_login(Login::Off, 3, true);
    assert_eq!((off.login, off.off_because), (Login::Off, None));
    assert_eq!(LoginOff::NoProvider.word(), "no-provider");
    assert_eq!(LoginOff::NoHttps.word(), "no-https");
}
