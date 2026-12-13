//! The accounts file's text (plan task Q2, ADR k68q note 2026-12-13): the golden file, the round
//! trip, and what the a4 reader refuses.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::{
    ACCOUNTS_FORMAT, AccountsFileError, Bytes, InstanceSettings, SettingsError, decode, encode,
};

const GOLDEN: &str = include_str!("fixtures/accounts_v1_settings.json");

/// The architect's exact text: two-space indent, a final newline, `null` for the unset total.
#[test]
fn the_default_settings_are_the_golden_file() {
    assert_eq!(ACCOUNTS_FORMAT, 1);
    assert_eq!(encode(&InstanceSettings::default()), GOLDEN);
    assert_eq!(decode(GOLDEN).unwrap(), InstanceSettings::default());
    assert_eq!(
        GOLDEN,
        "{\n  \"format\": 1,\n  \"settings\": {\n    \"room_quota\": 2000000000,\n    \"total_quota\": null\n  },\n  \"accounts\": []\n}\n"
    );
}

#[test]
fn set_quotas_survive_an_encode_and_a_decode() {
    let settings = InstanceSettings {
        room_quota: Bytes(5_000_000_000),
        total_quota: Some(Bytes(100_000_000_000)),
    };
    let text = encode(&settings);
    assert!(text.contains("\"room_quota\": 5000000000,"));
    assert!(text.contains("\"total_quota\": 100000000000\n"));
    assert!(text.ends_with("}\n"));
    assert_eq!(decode(&text).unwrap(), settings);
    assert_eq!(encode(&decode(&text).unwrap()), text, "stable");
}

fn with(replaced: &str, by: &str) -> String {
    assert!(GOLDEN.contains(replaced));
    GOLDEN.replacen(replaced, by, 1)
}

/// An unknown key, at the top or in the settings, is a damaged file, not ignored: a newer
/// build's setting must never be dropped by an older one.
#[test]
fn an_unknown_key_is_refused() {
    for text in [
        with("\"accounts\": []", "\"accounts\": [], \"login\": true"),
        with(
            "\"total_quota\": null",
            "\"total_quota\": null, \"login\": true",
        ),
    ] {
        assert!(matches!(decode(&text), Err(AccountsFileError::Damaged(_))));
    }
}

#[test]
fn a_missing_key_is_refused() {
    for text in [
        with("    \"total_quota\": null\n", ""),
        with("\"room_quota\": 2000000000,", ""),
    ] {
        assert!(
            matches!(decode(&text), Err(AccountsFileError::Damaged(_))),
            "{text}"
        );
    }
    assert!(matches!(decode(""), Err(AccountsFileError::Damaged(_))));
    assert!(matches!(
        decode(&format!("{GOLDEN}x")),
        Err(AccountsFileError::Damaged(_))
    ));
}

#[test]
fn a_non_empty_accounts_list_is_refused() {
    let text = with("\"accounts\": []", "\"accounts\": [{}]");
    assert_eq!(decode(&text), Err(AccountsFileError::Accounts));
}

#[test]
fn another_format_is_refused() {
    let text = with("\"format\": 1", "\"format\": 2");
    assert_eq!(decode(&text), Err(AccountsFileError::Format(2)));
}

#[test]
fn a_quota_below_the_minimum_or_not_a_whole_number_is_refused() {
    let small = with("2000000000", "999999");
    assert_eq!(
        decode(&small),
        Err(AccountsFileError::Setting(SettingsError::QuotaTooSmall))
    );
    let total = with("\"total_quota\": null", "\"total_quota\": 5");
    assert!(matches!(decode(&total), Err(AccountsFileError::Setting(_))));
    for bad in ["-1", "1.5", "\"2000000000\"", "null"] {
        let text = with("2000000000", bad);
        assert!(
            matches!(decode(&text), Err(AccountsFileError::Damaged(_))),
            "{bad}"
        );
    }
}
