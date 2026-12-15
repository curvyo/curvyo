//! The accounts file's text (plan tasks Q2 and B1.1, ADR k68q notes 2026-12-13 and 2026-12-14):
//! the golden files, the round trip, and what the reader refuses.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::{
    ACCOUNTS_FORMAT, ACCOUNTS_MAX, Account, AccountId, AccountStatus, Accounts, AccountsFile,
    AccountsFileError, Bytes, Day, InstanceSettings, Login, ProviderId, SettingsError, UnixTime,
    decode, encode,
};

/// What slice a4 wrote; read unchanged, with the defaults of the settings it lacks.
const A4: &str = include_str!("fixtures/accounts_v1_settings.json");
const DEFAULTS: &str = include_str!("fixtures/accounts_v1_defaults.json");
const TWO: &str = include_str!("fixtures/accounts_v1_two_accounts.json");
/// What slice b2 writes: every key, in the order of the ADR.
const B2_DEFAULTS: &str = include_str!("fixtures/accounts_v1_b2_defaults.json");
const B2_TWO: &str = include_str!("fixtures/accounts_v1_b2_two_accounts.json");
const B2: &str = include_str!("fixtures/accounts_v1_b2.json");

fn account(id: u8, subject: &str) -> Account {
    Account {
        id: AccountId([id; 16]),
        provider: ProviderId::new("kc").unwrap(),
        issuer: "https://id.example.org".to_owned(),
        subject: subject.to_owned(),
        display_name: subject.to_owned(),
        created: Day::parse("2026-12-14").unwrap(),
        last_sign_in: Day::parse("2026-12-14").unwrap(),
        quota: None,
        status: AccountStatus::Enabled,
    }
}

/// The architect's exact text: two-space indent, a final newline, `null` for the unset total.
#[test]
fn the_default_settings_are_the_golden_file() {
    assert_eq!(ACCOUNTS_FORMAT, 1);
    assert_eq!(encode(&AccountsFile::default()), B2_DEFAULTS);
    assert_eq!(decode(B2_DEFAULTS).unwrap(), AccountsFile::default());
    assert_eq!(
        decode(DEFAULTS).unwrap(),
        AccountsFile::default(),
        "slice b1's file reads with the defaults of b2"
    );
    assert_eq!(
        B2_DEFAULTS,
        "{\n  \"format\": 1,\n  \"settings\": {\n    \"room_quota\": 2000000000,\n    \"total_quota\": null,\n    \"login\": \"off\",\n    \"grace_days\": 30,\n    \"grace_end\": null,\n    \"create_on_first_login\": false\n  },\n  \"accounts\": []\n}\n"
    );
}

/// An a4 file has no `login` and no `create_on_first_login`: it reads with the defaults.
#[test]
fn a_file_of_slice_a4_reads_with_the_defaults_of_the_new_settings() {
    assert_eq!(decode(A4).unwrap(), AccountsFile::default());
}

#[test]
fn two_accounts_are_the_golden_file_sorted_by_id() {
    let file = decode(TWO).unwrap();
    assert_eq!(file.settings.login, Login::Optional);
    assert_eq!(file.accounts.len(), 2);
    assert!(
        file.accounts
            .iter()
            .all(|a| a.quota.is_none() && a.enabled())
    );
    assert_eq!(encode(&file), B2_TWO, "slice b1's file, written by b2");
    assert_eq!(decode(B2_TWO).unwrap(), file);
    let mut accounts = Accounts::default();
    let mut ben = account(0xff, "a81f00c4e5d2");
    ben.id = AccountId::parse("ffeeddccbbaa99887766554433221100").unwrap();
    ben.provider = ProviderId::new("authentik").unwrap();
    ben.issuer = "https://auth.example.org/application/o/curvyo/".to_owned();
    ben.display_name = "ben".to_owned();
    let mut marc = account(0, "f81d4fae-7dec-11d0-a765-00a0c91e6bf6");
    marc.id = AccountId::parse("00112233445566778899aabbccddeeff").unwrap();
    marc.provider = ProviderId::new("keycloak").unwrap();
    marc.issuer = "https://id.example.org/realms/main".to_owned();
    marc.display_name = "marc".to_owned();
    accounts.insert(ben).unwrap();
    accounts.insert(marc).unwrap();
    let built = AccountsFile {
        settings: InstanceSettings {
            login: Login::Optional,
            ..InstanceSettings::default()
        },
        accounts,
    };
    assert_eq!(
        encode(&built),
        B2_TWO,
        "inserted in any order, written by id"
    );
}

#[test]
fn set_quotas_and_strings_survive_an_encode_and_a_decode() {
    let mut accounts = Accounts::default();
    let mut odd = account(1, "sub \"quoted\" \\ \u{e9} \u{1f600}");
    odd.display_name = "na\u{ef}ve\ttab".to_owned();
    accounts.insert(odd).unwrap();
    let file = AccountsFile {
        settings: InstanceSettings {
            room_quota: Bytes(5_000_000_000),
            total_quota: Some(Bytes(100_000_000_000)),
            login: Login::Optional,
            create_on_first_login: true,
            ..InstanceSettings::default()
        },
        accounts,
    };
    let text = encode(&file);
    assert!(text.contains("\"room_quota\": 5000000000,"));
    assert!(text.contains("\"total_quota\": 100000000000,"));
    assert!(text.contains("\"create_on_first_login\": true\n"));
    assert!(text.contains("\\\"quoted\\\" \\\\ \u{e9} \u{1f600}"));
    assert!(text.contains("na\u{ef}ve\\ttab"));
    assert!(text.ends_with("}\n"));
    assert_eq!(decode(&text).unwrap(), file);
    assert_eq!(encode(&decode(&text).unwrap()), text, "stable");
}

fn with(from: &str, replaced: &str, by: &str) -> String {
    assert!(from.contains(replaced), "{replaced}");
    from.replacen(replaced, by, 1)
}

/// An unknown key, at the top, in the settings or in an account, is a damaged file, not ignored:
/// a newer build's value must never be dropped by an older one.
#[test]
fn an_unknown_key_is_refused() {
    for text in [
        with(
            DEFAULTS,
            "\"accounts\": []",
            "\"accounts\": [], \"x\": true",
        ),
        with(
            DEFAULTS,
            "\"total_quota\": null",
            "\"total_quota\": null, \"grace\": 1",
        ),
        with(
            TWO,
            "\"display_name\": \"marc\"",
            "\"display_name\": \"marc\", \"email\": \"m\"",
        ),
    ] {
        assert!(matches!(decode(&text), Err(AccountsFileError::Damaged(_))));
    }
}

#[test]
fn a_missing_key_is_refused() {
    for text in [
        with(DEFAULTS, "    \"total_quota\": null,\n", ""),
        with(DEFAULTS, "\"room_quota\": 2000000000,", ""),
        with(
            TWO,
            "      \"issuer\": \"https://id.example.org/realms/main\",\n",
            "",
        ),
    ] {
        assert!(
            matches!(decode(&text), Err(AccountsFileError::Damaged(_))),
            "{text}"
        );
    }
    assert!(matches!(decode(""), Err(AccountsFileError::Damaged(_))));
    assert!(matches!(
        decode(&format!("{DEFAULTS}x")),
        Err(AccountsFileError::Damaged(_))
    ));
}

/// Slice b2's golden: login required with its grace end, a disabled account with a quota.
#[test]
fn the_b2_file_is_the_golden_file_and_round_trips() {
    let file = decode(B2).unwrap();
    assert_eq!(file.settings.login, Login::Required);
    assert_eq!(file.settings.grace_days, 14);
    assert_eq!(file.settings.grace_end, Some(UnixTime(1_799_798_400)));
    assert_eq!(UnixTime(1_799_798_400).utc_text(), "2027-01-13T00:00:00Z");
    let ben = file
        .accounts
        .find(
            "https://auth.example.org/application/o/curvyo/",
            "a81f00c4e5d2",
        )
        .unwrap();
    assert_eq!(ben.status, AccountStatus::Disabled);
    assert_eq!(ben.quota, Some(Bytes(5_000_000_000)));
    assert_eq!(encode(&file), B2);
}

/// The grace end is set exactly while login is `required`; a quota of an account is at least 1 MB;
/// a status is one of three words.
#[test]
fn the_b2_keys_are_checked() {
    let without_end = with(B2, "\"grace_end\": 1799798400", "\"grace_end\": null");
    assert_eq!(
        decode(&without_end),
        Err(AccountsFileError::Setting(SettingsError::GraceMismatch))
    );
    let stray_end = with(
        B2_DEFAULTS,
        "\"grace_end\": null",
        "\"grace_end\": 1799798400",
    );
    assert_eq!(
        decode(&stray_end),
        Err(AccountsFileError::Setting(SettingsError::GraceMismatch))
    );
    let long = with(B2, "\"grace_days\": 14", "\"grace_days\": 366");
    assert_eq!(
        decode(&long),
        Err(AccountsFileError::Setting(SettingsError::GraceDaysTooLarge))
    );
    let small = with(B2, "\"quota\": 5000000000", "\"quota\": 999999");
    assert_eq!(
        decode(&small),
        Err(AccountsFileError::Setting(SettingsError::QuotaTooSmall))
    );
    for text in [
        with(B2, "\"status\": \"disabled\"", "\"status\": \"gone\""),
        with(B2, "\"quota\": 5000000000", "\"quota\": \"5\""),
        with(B2, "\"grace_days\": 14", "\"grace_days\": -1"),
    ] {
        assert!(matches!(decode(&text), Err(AccountsFileError::Damaged(_))));
    }
    let deleting = with(B2, "\"status\": \"disabled\"", "\"status\": \"deleting\"");
    assert_eq!(
        decode(&deleting)
            .unwrap()
            .accounts
            .iter()
            .filter(|a| a.status == AccountStatus::Deleting)
            .count(),
        1
    );
    // A b1 reader's world: no account key of b2 means enabled without a quota.
    assert!(decode(TWO).unwrap().accounts.iter().all(Account::enabled));
}

/// A b1 reader refuses `required` (it never runs that cloud weaker); b2 reads it with its end.
#[test]
fn a_login_of_another_word_is_refused() {
    for word in ["on", "Optional", "true", "REQUIRED"] {
        let text = with(
            DEFAULTS,
            "\"login\": \"off\"",
            &format!("\"login\": \"{word}\""),
        );
        assert!(
            matches!(decode(&text), Err(AccountsFileError::Damaged(_))),
            "{word}"
        );
    }
    let text = with(
        DEFAULTS,
        "\"create_on_first_login\": false",
        "\"create_on_first_login\": 1",
    );
    assert!(matches!(decode(&text), Err(AccountsFileError::Damaged(_))));
}

#[test]
fn another_format_is_refused() {
    let text = with(DEFAULTS, "\"format\": 1", "\"format\": 2");
    assert_eq!(decode(&text), Err(AccountsFileError::Format(2)));
}

#[test]
fn a_quota_below_the_minimum_or_not_a_whole_number_is_refused() {
    let small = with(DEFAULTS, "2000000000", "999999");
    assert_eq!(
        decode(&small),
        Err(AccountsFileError::Setting(SettingsError::QuotaTooSmall))
    );
    let total = with(DEFAULTS, "\"total_quota\": null", "\"total_quota\": 5");
    assert!(matches!(decode(&total), Err(AccountsFileError::Setting(_))));
    for bad in ["-1", "1.5", "\"2000000000\"", "null"] {
        let text = with(DEFAULTS, "2000000000", bad);
        assert!(
            matches!(decode(&text), Err(AccountsFileError::Damaged(_))),
            "{bad}"
        );
    }
}

#[test]
fn an_account_record_that_is_not_valid_is_refused() {
    for (replaced, by) in [
        (
            "00112233445566778899aabbccddeeff",
            "00112233445566778899AABBCCDDEEFF",
        ),
        ("00112233445566778899aabbccddeeff", "0011"),
        ("\"provider\": \"keycloak\"", "\"provider\": \"Key Cloak\""),
        ("\"created\": \"2026-12-14\"", "\"created\": \"2026-02-30\""),
        (
            "\"last_sign_in\": \"2026-12-14\"",
            "\"last_sign_in\": \"yesterday\"",
        ),
    ] {
        let text = with(TWO, replaced, by);
        assert!(
            matches!(decode(&text), Err(AccountsFileError::Damaged(_))),
            "{by}"
        );
    }
}

/// Two accounts with one id, or one identity (issuer and subject), are a damaged file.
#[test]
fn a_duplicate_id_or_identity_is_refused() {
    let same_id = with(
        TWO,
        "ffeeddccbbaa99887766554433221100",
        "00112233445566778899aabbccddeeff",
    );
    let same_identity = with(TWO, "a81f00c4e5d2", "f81d4fae-7dec-11d0-a765-00a0c91e6bf6").replace(
        "https://auth.example.org/application/o/curvyo/",
        "https://id.example.org/realms/main",
    );
    for text in [same_id, same_identity] {
        assert!(matches!(decode(&text), Err(AccountsFileError::Damaged(_))));
    }
}

/// Identity is the pair (issuer, subject): the same subject at another issuer is another account.
#[test]
fn identity_is_the_pair_of_issuer_and_subject() {
    let mut accounts = Accounts::default();
    accounts.insert(account(1, "s")).unwrap();
    let mut other = account(2, "s");
    other.issuer = "https://other.example".to_owned();
    accounts.insert(other).unwrap();
    assert_eq!(
        accounts.find("https://id.example.org", "s").unwrap().id.0[0],
        1
    );
    assert_eq!(
        accounts.find("https://other.example", "s").unwrap().id.0[0],
        2
    );
    assert!(accounts.find("https://id.example.org", "t").is_none());
    assert!(accounts.insert(account(3, "s")).is_err(), "same identity");
    assert!(accounts.insert(account(1, "t")).is_err(), "same id");
}

/// ADR k68q note 2026-12-14 decision 4: 10,000 accounts, the next is refused.
#[test]
fn the_table_holds_at_most_ten_thousand_accounts() {
    let mut accounts = Accounts::default();
    for n in 0..ACCOUNTS_MAX {
        let mut next = account(0, &format!("s{n}"));
        next.id = AccountId({
            let mut id = [0_u8; 16];
            id[..8].copy_from_slice(&u64::try_from(n).unwrap().to_be_bytes());
            id
        });
        accounts.insert(next).unwrap();
    }
    assert_eq!(accounts.len(), 10_000);
    let mut one_more = account(9, "more");
    one_more.id = AccountId([9; 16]);
    assert_eq!(
        accounts.insert(one_more),
        Err(curvyo_account_core::AccountsError::Full)
    );
}

/// Deletion (b2b): an account leaves the table by id and its identity is free again.
#[test]
fn a_removed_account_frees_its_identity() {
    let mut accounts = Accounts::default();
    accounts.insert(account(1, "ada")).unwrap();
    accounts.insert(account(2, "bob")).unwrap();
    let gone = accounts.remove(&AccountId([1; 16])).unwrap();
    assert_eq!(gone.subject, "ada");
    assert!(accounts.get(&AccountId([1; 16])).is_none());
    assert!(accounts.find("https://id.example.org", "ada").is_none());
    assert!(accounts.remove(&AccountId([1; 16])).is_none(), "once");
    assert_eq!(accounts.len(), 1);
    accounts.insert(account(3, "ada")).unwrap();
}

/// A name over the bound the sign-in cuts to (64 characters, 255 bytes) is a damaged file: the
/// admin socket's row bound rests on it (architect follow-up S2).
#[test]
fn a_display_name_over_the_bound_is_refused() {
    let named = |name: &str| {
        with(
            TWO,
            "\"display_name\": \"marc\"",
            &format!("\"display_name\": \"{name}\""),
        )
    };
    // At the bounds: 64 characters, and 63 four-byte characters (252 bytes).
    assert!(decode(&named(&"a".repeat(64))).is_ok());
    assert!(decode(&named(&"\u{1f642}".repeat(63))).is_ok());
    // Over: 65 characters; 64 four-byte characters are 256 bytes.
    for name in ["a".repeat(65), "\u{1f642}".repeat(64)] {
        assert!(
            matches!(decode(&named(&name)), Err(AccountsFileError::Damaged(_))),
            "{} chars",
            name.chars().count()
        );
    }
}
