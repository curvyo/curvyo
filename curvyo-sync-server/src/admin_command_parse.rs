//! The values of the `admin` command line: a quota and the settings `settings set` takes.

use curvyo_account_core::{Bytes, Day, Login, SettingKey, SettingValue};

use super::Command;
use crate::admin_text::parse_size;

/// A quota as typed: `none` clears it.
pub(super) fn quota_of(text: &str) -> Result<Option<Bytes>, String> {
    if text == "none" {
        return Ok(None);
    }
    parse_size(text).map(|bytes| Some(Bytes(bytes))).ok_or_else(|| {
        format!("{text} is not a size: use a whole number with kB, MB, GB or TB, for example 5GB, or none")
    })
}

pub(super) fn settings_set(key: &str, value: &str) -> Result<Command, String> {
    let key = match key {
        "room_quota" => SettingKey::RoomQuota,
        "total_quota" => SettingKey::TotalQuota,
        "login" => SettingKey::Login,
        "create_on_first_login" => SettingKey::CreateOnFirstLogin,
        "grace_days" => SettingKey::GraceDays,
        "grace_end" => SettingKey::GraceEnd,
        other => {
            return Err(format!(
                "{other} is not a setting (room_quota, total_quota, login, grace_days, grace_end \
                 or create_on_first_login)"
            ));
        }
    };
    let value = match key {
        SettingKey::Login => match value {
            "off" => SettingValue::Login(Login::Off),
            "optional" => SettingValue::Login(Login::Optional),
            "required" => SettingValue::Login(Login::Required),
            other => {
                return Err(format!(
                    "{other} is not a login: use off, optional or required"
                ));
            }
        },
        SettingKey::GraceDays => value
            .parse::<u16>()
            .map(SettingValue::Days)
            .map_err(|_| format!("{value} is not a number of days (0 to 365)"))?,
        SettingKey::GraceEnd => Day::parse(value)
            .map(SettingValue::Day)
            .ok_or_else(|| format!("{value} is not a date: use YYYY-MM-DD"))?,
        SettingKey::CreateOnFirstLogin => match value {
            "on" => SettingValue::Flag(true),
            "off" => SettingValue::Flag(false),
            other => return Err(format!("{other} is not on or off")),
        },
        SettingKey::RoomQuota | SettingKey::TotalQuota if value == "off" => {
            SettingValue::Quota(None)
        }
        SettingKey::RoomQuota | SettingKey::TotalQuota => {
            let bytes = parse_size(value).ok_or_else(|| {
                format!(
                    "{value} is not a size: use a whole number with kB, MB, GB or TB, for example 5GB"
                )
            })?;
            SettingValue::Quota(Some(Bytes(bytes)))
        }
    };
    Ok(Command::SettingsSet { key, value })
}
