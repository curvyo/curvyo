//! The admin command's texts: sizes, UTC times and the lines of each answer (UX notes 7.6).

use std::collections::BTreeMap;

use curvyo_account_core::{Bytes, Effective, InstanceSettings, SettingKey};

use crate::admin_text_accounts::{
    Change, account_setting_now, creation_line, grace_line, login_line, shown_name,
};
use crate::admin_wire::{ConnectorSeen, RoomRow};

const UNITS: [(&str, u64); 4] = [
    ("TB", 1_000_000_000_000),
    ("GB", 1_000_000_000),
    ("MB", 1_000_000),
    ("kB", 1_000),
];

/// A size for a room's line: decimal units, rounded ("412 MB", "4.2 MB", "812 B").
pub(crate) fn approximate(bytes: u64) -> String {
    for (name, unit) in UNITS {
        if bytes >= unit {
            // Display only: a rounded value of at most three digits.
            #[allow(clippy::cast_precision_loss)]
            let value = bytes as f64 / unit as f64;
            let text = if value >= 100.0 {
                format!("{value:.0}")
            } else {
                format!("{value:.1}")
            };
            return format!("{} {name}", text.trim_end_matches(".0"));
        }
    }
    format!("{bytes} B")
}

/// A quota exactly: the largest unit it is a whole multiple of ("5 GB", "1500 MB"), else bytes.
pub(crate) fn exact(bytes: u64) -> String {
    for (name, unit) in UNITS {
        if bytes >= unit && bytes.is_multiple_of(unit) {
            return format!("{} {name}", bytes / unit);
        }
    }
    format!("{bytes} bytes")
}

/// Reads a size the admin typed: whole bytes, or a whole number with `kB`, `MB`, `GB` or `TB`
/// (decimal, any case), e.g. `5GB`.
pub(crate) fn parse_size(text: &str) -> Option<u64> {
    let lower = text.to_ascii_lowercase();
    let (digits, unit) = match UNITS
        .iter()
        .find(|(name, _)| lower.ends_with(&name.to_ascii_lowercase()))
    {
        Some((name, unit)) => (&lower[..lower.len() - name.len()], *unit),
        None => (lower.as_str(), 1),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u64>().ok()?.checked_mul(unit)
}

/// `YYYY-MM-DD HH:MM` in UTC for Unix seconds, by the civil-from-days rule (no date crate).
pub(crate) fn utc_minute(unix: u64) -> String {
    let days = i64::try_from(unix / 86_400).unwrap_or(i64::MAX / 2);
    let secs = unix % 86_400;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        secs / 3_600,
        secs % 3_600 / 60
    )
}

const HEADER: &str =
    "ROOM                              SIZE     RECORDS  DEVICES  LAST ACTIVITY     ACCOUNT";

/// The `rooms` table: a header and a line per room, newest activity first; the ACCOUNT column is
/// the display name `names` has for the room's account, `-` for an unlinked room. A CONNECTOR
/// column follows at the right when a connector's room is listed (UX notes 23.1): "online since
/// <UTC minute>" or "offline", empty for any other room **(Proposal: absent without one)**.
pub(crate) fn rooms_table(rooms: &[RoomRow], names: &BTreeMap<String, String>) -> String {
    let accounts: Vec<String> = rooms
        .iter()
        .map(|row| {
            row.account.as_ref().map_or_else(
                || "-".to_owned(),
                |id| names.get(id).map_or_else(|| id.clone(), |n| shown_name(n)),
            )
        })
        .collect();
    let connectors = rooms.iter().any(|row| row.connector.is_some());
    let width = accounts
        .iter()
        .map(|a| a.chars().count())
        .chain([HEADER.len() - HEADER.trim_end_matches("ACCOUNT").len()])
        .max()
        .unwrap_or(0);
    let mut lines = vec![if connectors {
        format!("{HEADER:<pad$}  CONNECTOR", pad = HEADER.len() - 7 + width)
    } else {
        HEADER.to_owned()
    }];
    for (row, account) in rooms.iter().zip(accounts) {
        let last = if row.last_activity == 0 {
            "-".to_owned()
        } else {
            utc_minute(row.last_activity)
        };
        let connector = match row.connector {
            Some(ConnectorSeen::OnlineSince(at)) => format!("online since {}", utc_minute(at)),
            Some(ConnectorSeen::Offline) => "offline".to_owned(),
            None => String::new(),
        };
        let line = format!(
            "{}  {:<7}  {:>7}  {:>7}  {last:<16}  {account:<width$}  {connector}",
            row.room,
            approximate(row.bytes),
            row.records,
            row.devices
        );
        lines.push(line.trim_end().to_owned());
    }
    lines.join("\n")
}

/// The `settings` listing at `now` (Unix seconds).
pub(crate) fn settings_lines(
    settings: &InstanceSettings,
    effective: Effective,
    now: u64,
) -> String {
    format!(
        "Room quota: {}\nTotal quota: {}\n{}\n{}\n{}",
        exact(settings.room_quota.0),
        quota_or_off(settings.total_quota),
        login_line(settings, effective, now),
        grace_line(settings),
        creation_line(settings)
    )
}

fn quota_or_off(value: Option<Bytes>) -> String {
    value.map_or_else(|| "off".to_owned(), |b| exact(b.0))
}

/// The answer to `settings set`: "Room quota is now 5 GB."
pub(crate) fn settings_now(
    key: SettingKey,
    settings: &InstanceSettings,
    change: &Change,
) -> String {
    match key {
        SettingKey::RoomQuota => format!("Room quota is now {}.", exact(settings.room_quota.0)),
        SettingKey::TotalQuota => {
            format!("Total quota is now {}.", quota_or_off(settings.total_quota))
        }
        SettingKey::Login
        | SettingKey::CreateOnFirstLogin
        | SettingKey::GraceDays
        | SettingKey::GraceEnd => account_setting_now(key, settings, change),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_decimal_and_rounded_for_a_room() {
        assert_eq!(approximate(0), "0 B");
        assert_eq!(approximate(812), "812 B");
        assert_eq!(approximate(4_200_000), "4.2 MB");
        assert_eq!(approximate(412_000_000), "412 MB");
        assert_eq!(approximate(5_000_000_000), "5 GB");
        assert_eq!(approximate(2_000_000_000_000), "2 TB");
    }

    #[test]
    fn a_quota_is_shown_exactly() {
        assert_eq!(exact(2_000_000_000), "2 GB");
        assert_eq!(exact(1_500_000_000), "1500 MB");
        assert_eq!(exact(1_000_000), "1 MB");
        assert_eq!(exact(1_234_567), "1234567 bytes");
    }

    #[test]
    fn typed_sizes_are_whole_numbers_with_a_decimal_unit() {
        assert_eq!(parse_size("5GB"), Some(5_000_000_000));
        assert_eq!(parse_size("5gb"), Some(5_000_000_000));
        assert_eq!(parse_size("800kB"), Some(800_000));
        assert_eq!(parse_size("3TB"), Some(3_000_000_000_000));
        assert_eq!(parse_size("1000000"), Some(1_000_000));
        for bad in [
            "",
            "GB",
            "5 GB",
            "1.5GB",
            "-5GB",
            "5GiB",
            "five",
            "99999999999999TB",
        ] {
            assert_eq!(parse_size(bad), None, "{bad}");
        }
    }

    #[test]
    fn times_are_utc_minutes() {
        assert_eq!(utc_minute(0), "1970-01-01 00:00");
        assert_eq!(utc_minute(1_796_824_920), "2026-12-09 14:02");
        assert_eq!(utc_minute(1_709_251_140), "2024-02-29 23:59");
        assert_eq!(utc_minute(951_782_400), "2000-02-29 00:00");
    }

    /// UX notes 7.6: one header, one line per room, no name.
    #[test]
    fn the_table_has_a_header_and_a_line_per_room() {
        let row = RoomRow {
            room: "3fa9c2d1e07b4a55c0de11aa98b2f310".to_owned(),
            bytes: 412_000_000,
            records: 18_204,
            devices: 3,
            last_activity: 1_796_824_920,
            account: None,
            group: false,
            connector: None,
        };
        let table = rooms_table(std::slice::from_ref(&row), &BTreeMap::new());
        let mut lines = table.lines();
        assert_eq!(lines.next(), Some(HEADER));
        assert_eq!(
            lines.next(),
            Some(
                "3fa9c2d1e07b4a55c0de11aa98b2f310  412 MB     18204        3  2026-12-09 14:02  -"
            )
        );
        assert_eq!(lines.next(), None);
        assert_eq!(rooms_table(&[], &BTreeMap::new()), HEADER);
        // UX notes 15.11: the ACCOUNT column is the display name.
        let linked = RoomRow {
            account: Some("00112233445566778899aabbccddeeff".to_owned()),
            ..row
        };
        let names = BTreeMap::from([(
            "00112233445566778899aabbccddeeff".to_owned(),
            "marc".to_owned(),
        )]);
        assert!(
            rooms_table(&[linked], &names)
                .lines()
                .nth(1)
                .unwrap()
                .ends_with("2026-12-09 14:02  marc")
        );
    }

    /// UX notes 23.1: a connector's room says "online since" or "offline" in a CONNECTOR column
    /// at the right; another room's cell is empty.
    #[test]
    fn a_connectors_room_says_online_since_or_offline() {
        let row = |n: u8, connector| RoomRow {
            room: format!("{n:02x}").repeat(16),
            bytes: 12_000,
            records: 38,
            devices: 3,
            last_activity: 1_796_824_920,
            account: None,
            group: false,
            connector,
        };
        let table = rooms_table(
            &[
                row(1, None),
                row(2, Some(ConnectorSeen::OnlineSince(1_796_824_920))),
                row(3, Some(ConnectorSeen::Offline)),
            ],
            &BTreeMap::new(),
        );
        assert_eq!(
            table,
            "ROOM                              SIZE     RECORDS  DEVICES  LAST ACTIVITY     ACCOUNT  CONNECTOR\n\
             01010101010101010101010101010101  12 kB         38        3  2026-12-09 14:02  -\n\
             02020202020202020202020202020202  12 kB         38        3  2026-12-09 14:02  -        online since 2026-12-09 14:02\n\
             03030303030303030303030303030303  12 kB         38        3  2026-12-09 14:02  -        offline"
        );
    }

    #[test]
    fn settings_read_as_the_note_says() {
        let settings = InstanceSettings::default();
        let effective = curvyo_account_core::effective_login(settings.login, 0, false);
        assert_eq!(
            settings_lines(&settings, effective, 0),
            "Room quota: 2 GB\nTotal quota: off\nLogin: off\nGrace period: 30 days\nAccounts at first sign-in: not created"
        );
        let raised = InstanceSettings {
            room_quota: Bytes(5_000_000_000),
            ..InstanceSettings::default()
        };
        assert_eq!(
            settings_now(SettingKey::RoomQuota, &raised, &Change::default()),
            "Room quota is now 5 GB."
        );
        assert_eq!(
            settings_now(SettingKey::TotalQuota, &raised, &Change::default()),
            "Total quota is now off."
        );
    }
}
