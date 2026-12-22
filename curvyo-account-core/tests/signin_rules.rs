//! The pure rules of a sign-in (plan task B1.1, criteria 22 to 24, 26, 38, 111): the transaction,
//! the callback's checks, the claims mapping, the admin names and the decision.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::callback::{
    AUTH_TIME_MAX_AGE, CallbackError, IAT_FUTURE, IAT_PAST, Query, SUBJECT_MAX, auth_time_ok,
    check_query, iat_ok, subject_ok,
};
use curvyo_account_core::claims::{Claims, Filters, display_name, identity};
use curvyo_account_core::refused::Reason;
use curvyo_account_core::signin::{Decision, decide};
use curvyo_account_core::transaction::{
    Intent, TRANSACTION_LIFETIME, TRANSACTIONS_MAX, Transaction, Transactions,
};
use curvyo_account_core::{
    ACCOUNTS_MAX, Account, AccountId, AccountStatus, Accounts, AdminName, AdminNames, ProviderId,
    Seconds, Secret, UnixTime,
};

const T: UnixTime = UnixTime(1_797_235_200);

fn secret(n: u8) -> Secret {
    Secret([n; 32])
}

fn provider() -> ProviderId {
    ProviderId::new("kc").unwrap()
}

fn transaction(created: UnixTime) -> Transaction {
    Transaction {
        provider: provider(),
        state: secret(1),
        nonce: secret(2),
        verifier: secret(3),
        created,
        session: None,
        intent: Intent::SignIn,
    }
}

/// Criterion 22 (ours): a transaction is single use and lives 10 minutes.
#[test]
fn a_transaction_is_used_once_and_lives_ten_minutes() {
    assert_eq!(TRANSACTION_LIFETIME, Seconds(600));
    let mut table = Transactions::default();
    table.insert(&secret(9), transaction(T), T).unwrap();
    assert_eq!(
        table.take(&secret(9), T.plus(Seconds(5))),
        Some(transaction(T))
    );
    assert_eq!(table.take(&secret(9), T.plus(Seconds(6))), None, "used");
    table.insert(&secret(9), transaction(T), T).unwrap();
    assert!(table.take(&secret(8), T).is_none(), "unknown");
    assert!(table.take(&secret(9), T.plus(Seconds(599))).is_some());
    table.insert(&secret(9), transaction(T), T).unwrap();
    assert_eq!(
        table.take(&secret(9), T.plus(Seconds(600))),
        None,
        "expired"
    );
    assert!(table.is_empty(), "an expired one is removed by the lookup");
}

#[test]
fn at_most_ten_thousand_transactions_are_held_and_expired_ones_make_room() {
    assert_eq!(TRANSACTIONS_MAX, 10_000);
    let mut table = Transactions::default();
    for n in 0..TRANSACTIONS_MAX {
        let mut id = [0_u8; 32];
        id[..8].copy_from_slice(&u64::try_from(n).unwrap().to_be_bytes());
        table.insert(&Secret(id), transaction(T), T).unwrap();
    }
    assert_eq!(table.len(), 10_000);
    assert!(table.insert(&secret(255), transaction(T), T).is_err());
    let later = T.plus(TRANSACTION_LIFETIME);
    table
        .insert(&secret(255), transaction(later), later)
        .unwrap();
    assert_eq!(table.len(), 1, "the expired ones went");
}

fn query<'a>(error: Option<&'a str>, state: &'a str, iss: Option<&'a str>) -> Query<'a> {
    Query { error, state, iss }
}

const ISSUER: &str = "https://id.example.org/realms/main";

/// ADR k68q decision 8 item 4: `error` first, then `state` by digest, then `iss`.
#[test]
fn the_callback_checks_error_state_and_iss_in_that_order() {
    let state = secret(1);
    let good = state.to_text();
    let check = |q: &Query<'_>, announced| check_query(q, &state, ISSUER, announced);
    assert_eq!(check(&query(None, &good, None), false), Ok(()));
    assert_eq!(check(&query(None, &good, Some(ISSUER)), false), Ok(()));
    assert_eq!(check(&query(None, &good, Some(ISSUER)), true), Ok(()));
    assert_eq!(
        check(&query(Some("access_denied"), &good, None), false),
        Err(CallbackError::ProviderError)
    );
    assert_eq!(
        check(&query(Some("access_denied"), "wrong", None), false),
        Err(CallbackError::ProviderError),
        "an error parameter wins over a wrong state"
    );
    for wrong in ["", "wrong", &secret(2).to_text(), &format!("{good}x")] {
        assert_eq!(
            check(&query(None, wrong, None), false),
            Err(CallbackError::State),
            "{wrong:?}"
        );
    }
    assert_eq!(
        check(&query(None, "wrong", Some("https://evil.example")), false),
        Err(CallbackError::State),
        "the state before the issuer"
    );
}

/// RFC 9207: a present `iss` equals the issuer; one the provider announced must be there.
#[test]
fn the_iss_parameter_must_equal_the_issuer_and_be_present_when_announced() {
    let state = secret(1);
    let good = state.to_text();
    for (iss, announced) in [
        (Some("https://evil.example"), false),
        (Some("https://id.example.org/realms/main/"), false),
        (Some(""), false),
        (None, true),
    ] {
        assert_eq!(
            check_query(&query(None, &good, iss), &state, ISSUER, announced),
            Err(CallbackError::Issuer),
            "{iss:?} {announced}"
        );
    }
}

/// ADR k68q decision 8 item 5: not later than now + 60 s, not earlier than now - 10 min.
#[test]
fn iat_must_lie_between_ten_minutes_ago_and_a_minute_ahead() {
    assert_eq!((IAT_FUTURE, IAT_PAST), (Seconds(60), Seconds(600)));
    let now = i64::try_from(T.0).unwrap();
    assert!(iat_ok(now, T));
    assert!(iat_ok(now + 60, T));
    assert!(
        !iat_ok(now + 61, T),
        "2 minutes ahead is refused, 61 s already"
    );
    assert!(iat_ok(now - 600, T));
    assert!(!iat_ok(now - 601, T), "11 minutes old is refused");
    assert!(!iat_ok(-5, T));
    assert!(!iat_ok(i64::MAX, T));
}

/// ADR k68q decision 8 item 5 and note 2026-12-14 decision 4: 1 to 255 characters, no control.
#[test]
fn a_subject_is_1_to_255_characters_without_a_control_character() {
    assert_eq!(SUBJECT_MAX, 255);
    for ok in [
        "x",
        "f81d4fae-7dec",
        &"\u{e9}".repeat(255),
        "a b",
        "\u{200b}",
    ] {
        assert!(subject_ok(ok), "{ok:?}");
    }
    for bad in [
        "",
        &"a".repeat(256),
        &"\u{e9}".repeat(256),
        "a\0b",
        "a\nb",
        "a\u{1f}b",
        "a\u{7f}b",
        "a\u{85}b",
        "a\u{9f}b",
    ] {
        assert!(!subject_ok(bad), "{bad:?}");
    }
}

fn claims() -> Claims {
    Claims {
        subject: "s-1".to_owned(),
        preferred_username: Some("marc".to_owned()),
        email: Some("marc@Example.ORG".to_owned()),
        email_verified: Some(true),
        groups: vec!["curvyo-users".to_owned()],
    }
}

fn filters(domain: Option<&str>, group: Option<&str>) -> Filters {
    Filters {
        email_domain: domain.map(str::to_owned),
        allow_group: group.map(str::to_owned),
    }
}

/// Criterion 24 and ADR k68q decision 2: the domain is compared without case, only for a
/// verified e-mail, and a string `email_verified` (read as absent) never passes.
#[test]
fn the_email_domain_filter_needs_a_verified_email_of_that_domain() {
    let id = identity(&claims(), &filters(Some("example.org"), None)).unwrap();
    assert_eq!(
        (id.subject.as_str(), id.display_name.as_str()),
        ("s-1", "marc")
    );
    for change in [
        |c: &mut Claims| c.email_verified = Some(false),
        |c: &mut Claims| c.email_verified = None,
        |c: &mut Claims| c.email = None,
        |c: &mut Claims| c.email = Some("marc@evil.example".to_owned()),
        |c: &mut Claims| c.email = Some("marc@sub.example.org".to_owned()),
        |c: &mut Claims| c.email = Some("marc@example.org.evil".to_owned()),
        |c: &mut Claims| c.email = Some("example.org".to_owned()),
    ] {
        let mut c = claims();
        change(&mut c);
        assert_eq!(
            identity(&c, &filters(Some("example.org"), None)),
            Err(Reason::EmailDomain)
        );
    }
    let mut last_at = claims();
    last_at.email = Some("a@evil.example@example.org".to_owned());
    assert!(identity(&last_at, &filters(Some("example.org"), None)).is_ok());
    let mut unverified = claims();
    unverified.email_verified = None;
    assert!(
        identity(&unverified, &filters(None, None)).is_ok(),
        "no filter, no check"
    );
}

#[test]
fn the_group_filter_needs_the_allowed_group() {
    assert!(identity(&claims(), &filters(None, Some("curvyo-users"))).is_ok());
    for groups in [
        vec![],
        vec!["curvyo-user".to_owned()],
        vec!["Curvyo-Users".to_owned()],
    ] {
        let mut c = claims();
        c.groups = groups;
        assert_eq!(
            identity(&c, &filters(None, Some("curvyo-users"))),
            Err(Reason::Group)
        );
    }
    let mut both = claims();
    both.email_verified = Some(false);
    both.groups = vec![];
    assert_eq!(
        identity(&both, &filters(Some("example.org"), Some("curvyo-users"))),
        Err(Reason::EmailDomain),
        "the e-mail is checked first"
    );
    assert_eq!(
        identity(&claims(), &filters(None, None)).unwrap().groups,
        ["curvyo-users"]
    );
}

/// A name that cannot be typed: zero-width and other format characters and the line and
/// paragraph separators are dropped, and a name that is blank after that is the subject.
#[test]
fn a_name_that_cannot_be_typed_is_cleaned_or_becomes_the_subject() {
    assert_eq!(
        display_name(Some("a\u{200b}b\u{200d}c\u{2060}d\u{feff}"), "s"),
        "abcd"
    );
    assert_eq!(
        display_name(Some("a\u{ad}b\u{180e}c\u{e0041}d"), "s"),
        "abcd"
    );
    assert_eq!(display_name(Some("a\u{2028}b\u{2029}c"), "s"), "abc");
    assert_eq!(
        display_name(Some("\u{200b}\u{2028}"), "the-subject"),
        "the-subject"
    );
    assert_eq!(display_name(Some("   "), "the-subject"), "the-subject");
    assert_eq!(
        display_name(Some(" \u{200b}\t "), "the-subject"),
        "the-subject"
    );
    assert_eq!(display_name(Some("marc"), "s"), "marc");
}

/// ADR k68q note 2026-12-14 decision 4: controls and bidirectional characters dropped, cut to
/// 64 characters and 255 bytes, empty becomes the subject.
#[test]
fn the_display_name_is_cleaned_cut_and_falls_back_to_the_subject() {
    assert_eq!(display_name(Some("marc"), "s"), "marc");
    assert_eq!(
        display_name(Some("ma\u{0}r\nc\u{202e}\u{200f}"), "s"),
        "marc"
    );
    assert_eq!(display_name(Some("a\u{2066}b\u{2069}c\u{61c}"), "s"), "abc");
    assert_eq!(display_name(None, "the-subject"), "the-subject");
    assert_eq!(display_name(Some(""), "the-subject"), "the-subject");
    assert_eq!(
        display_name(Some("\u{202e}\n"), "the-subject"),
        "the-subject"
    );
    assert_eq!(display_name(Some(&"a".repeat(100)), "s"), "a".repeat(64));
    // 64 characters of 3 bytes are 192 bytes: the 64-character cut applies first.
    assert_eq!(
        display_name(Some(&"\u{20ac}".repeat(100)), "s")
            .chars()
            .count(),
        64
    );
    // 64 characters of 4 bytes are 256 bytes: the byte cut is at a boundary, 63 characters.
    let wide = display_name(Some(&"\u{1f600}".repeat(100)), "s");
    assert_eq!((wide.chars().count(), wide.len()), (63, 252));
    assert_eq!(display_name(None, &"s".repeat(255)), "s".repeat(64));
}

fn names() -> AdminNames {
    AdminNames(vec![
        AdminName::Subject {
            provider: provider(),
            subject: "root".to_owned(),
        },
        AdminName::Group {
            provider: ProviderId::new("other").unwrap(),
            group: "curvyo-admins".to_owned(),
        },
    ])
}

/// ADR k68q decision 3: a subject entry and a group entry, each tied to its provider.
#[test]
fn an_admin_is_named_by_subject_or_by_group_of_that_provider() {
    let names = names();
    let groups = |g: &[&str]| g.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert!(names.names(&provider(), "root", &[]));
    assert!(!names.names(&provider(), "Root", &[]));
    assert!(!names.names(&ProviderId::new("other").unwrap(), "root", &[]));
    let other = ProviderId::new("other").unwrap();
    assert!(names.names(&other, "anyone", &groups(&["x", "curvyo-admins"])));
    assert!(
        !names.names(&provider(), "anyone", &groups(&["curvyo-admins"])),
        "other provider"
    );
    assert!(!names.names(&other, "anyone", &groups(&["curvyo-admin"])));
    assert!(names.names_subject(&provider(), "root"));
    assert!(
        !names.names_subject(&other, "anyone"),
        "a group entry names no subject"
    );
    assert!(AdminNames::default().is_empty());
    assert!(!AdminNames::default().names(&provider(), "root", &groups(&["curvyo-admins"])));
}

fn account(n: u8, issuer: &str, subject: &str) -> Account {
    let day = T.day();
    Account {
        id: AccountId([n; 16]),
        provider: provider(),
        issuer: issuer.to_owned(),
        subject: subject.to_owned(),
        display_name: "n".to_owned(),
        created: day,
        last_sign_in: day,
        quota: None,
        status: AccountStatus::Enabled,
    }
}

/// ADR k68q decision 4 (note 2026-12-14): an existing account signs in; a new one is created for
/// a named admin or with `create_on_first_login`; else refused; 10,000 is the limit.
#[test]
fn a_sign_in_signs_in_creates_or_is_refused() {
    let mut accounts = Accounts::default();
    accounts.insert(account(1, ISSUER, "s-1")).unwrap();
    // An account that exists signs in whatever else holds.
    assert_eq!(
        decide(&accounts, ISSUER, "s-1", false, false),
        Decision::Existing(AccountId([1; 16]))
    );
    // The pair is the identity: another issuer or subject is another person.
    assert_eq!(
        decide(&accounts, "https://other", "s-1", false, false),
        Decision::Refuse(Reason::NoAccount)
    );
    assert_eq!(
        decide(&accounts, ISSUER, "s-2", false, false),
        Decision::Refuse(Reason::NoAccount)
    );
    assert_eq!(
        decide(&accounts, ISSUER, "s-2", true, false),
        Decision::Create,
        "a named admin"
    );
    assert_eq!(
        decide(&accounts, ISSUER, "s-2", false, true),
        Decision::Create,
        "creation on"
    );
    assert_eq!(
        decide(&accounts, ISSUER, "s-2", true, true),
        Decision::Create
    );
}

#[test]
fn a_new_account_beyond_the_limit_is_refused_full_but_an_existing_one_signs_in() {
    let mut accounts = Accounts::default();
    for n in 0..ACCOUNTS_MAX {
        let mut next = account(0, ISSUER, &format!("s{n}"));
        next.id.0[..8].copy_from_slice(&u64::try_from(n).unwrap().to_be_bytes());
        accounts.insert(next).unwrap();
    }
    assert_eq!(
        decide(&accounts, ISSUER, "new", true, true),
        Decision::Refuse(Reason::Full)
    );
    assert_eq!(
        decide(&accounts, ISSUER, "new", false, false),
        Decision::Refuse(Reason::NoAccount)
    );
    assert!(matches!(
        decide(&accounts, ISSUER, "s5", false, false),
        Decision::Existing(_)
    ));
}

/// A disabled or deleting account's identity is refused `disabled`, whatever else holds.
#[test]
fn a_disabled_account_is_refused_not_signed_in_and_not_created_again() {
    let mut accounts = Accounts::default();
    let mut disabled = account(1, ISSUER, "s1");
    disabled.status = AccountStatus::Disabled;
    let mut deleting = account(2, ISSUER, "s2");
    deleting.status = AccountStatus::Deleting;
    accounts.insert(disabled).unwrap();
    accounts.insert(deleting).unwrap();
    for subject in ["s1", "s2"] {
        assert_eq!(
            decide(&accounts, ISSUER, subject, true, true),
            Decision::Refuse(Reason::Disabled),
            "{subject}"
        );
    }
}

/// ADR k68q note (b2), decision 8 item 6: the confirming sign-in lies within 300 s before now and
/// 60 s after it; a missing claim is not fresh.
#[test]
fn auth_time_must_be_within_five_minutes_before_and_a_minute_after_now() {
    assert_eq!(AUTH_TIME_MAX_AGE, Seconds(300));
    let now = i64::try_from(T.0).unwrap();
    assert!(auth_time_ok(Some(now), T));
    assert!(auth_time_ok(Some(now - 300), T), "300 s old");
    assert!(!auth_time_ok(Some(now - 301), T), "301 s old");
    assert!(auth_time_ok(Some(now + 60), T), "60 s ahead");
    assert!(!auth_time_ok(Some(now + 61), T), "61 s ahead");
    assert!(!auth_time_ok(None, T), "missing");
    assert!(!auth_time_ok(Some(i64::MIN), T));
    assert!(!auth_time_ok(Some(0), UnixTime(0).plus(Seconds(301))));
}

#[test]
fn a_deletion_transaction_names_its_account() {
    let mut deleting = transaction(T);
    deleting.intent = Intent::Delete(AccountId([4; 16]));
    assert_ne!(deleting, transaction(T));
    let mut table = Transactions::default();
    table.insert(&secret(9), deleting.clone(), T).unwrap();
    assert_eq!(table.take(&secret(9), T), Some(deleting));
}

#[test]
fn a_transactions_intent_can_be_read_without_using_it_up() {
    let mut table = Transactions::default();
    let mut deleting = transaction(T);
    deleting.intent = Intent::Delete(AccountId([4; 16]));
    table.insert(&secret(9), deleting, T).unwrap();
    assert_eq!(
        table.intent(&secret(9), T),
        Some(Intent::Delete(AccountId([4; 16])))
    );
    assert_eq!(table.intent(&secret(9), T.plus(Seconds(600))), None);
    assert!(table.take(&secret(9), T).is_some(), "still there");
    assert_eq!(table.intent(&secret(9), T), None);
}

/// The format-character table exists twice (here and in `curvyo-ui-core::account_text`); both
/// crates test the same literal boundary lists, so a change to one alone fails (architect S3).
#[test]
fn the_format_character_table_drops_exactly_the_boundary_list() {
    const DROPPED: [char; 35] = [
        '\u{ad}',
        '\u{600}',
        '\u{605}',
        '\u{61c}',
        '\u{6dd}',
        '\u{70f}',
        '\u{890}',
        '\u{891}',
        '\u{8e2}',
        '\u{180e}',
        '\u{200b}',
        '\u{200c}',
        '\u{200d}',
        '\u{200f}',
        '\u{2028}',
        '\u{2029}',
        '\u{202e}',
        '\u{2060}',
        '\u{2064}',
        '\u{2066}',
        '\u{206f}',
        '\u{feff}',
        '\u{fff9}',
        '\u{fffb}',
        '\u{110bd}',
        '\u{110cd}',
        '\u{13430}',
        '\u{1343f}',
        '\u{1bca0}',
        '\u{1bca3}',
        '\u{1d173}',
        '\u{1d17a}',
        '\u{e0001}',
        '\u{e0020}',
        '\u{e007f}',
    ];
    const KEPT: [char; 40] = [
        '\u{ac}',
        '\u{ae}',
        '\u{5ff}',
        '\u{606}',
        '\u{61b}',
        '\u{61d}',
        '\u{6dc}',
        '\u{6de}',
        '\u{70e}',
        '\u{710}',
        '\u{8e1}',
        '\u{8e3}',
        '\u{180d}',
        '\u{180f}',
        '\u{200a}',
        '\u{2010}',
        '\u{2027}',
        '\u{202f}',
        '\u{205f}',
        '\u{2065}',
        '\u{2070}',
        '\u{fefe}',
        '\u{ff00}',
        '\u{fff8}',
        '\u{fffc}',
        '\u{110bc}',
        '\u{110be}',
        '\u{110cc}',
        '\u{110ce}',
        '\u{1342f}',
        '\u{13440}',
        '\u{1bc9f}',
        '\u{1bca4}',
        '\u{1d172}',
        '\u{1d17b}',
        '\u{e0000}',
        '\u{e001f}',
        '\u{e0080}',
        '\u{e4}',
        '\u{1f642}',
    ];
    for c in DROPPED {
        assert_eq!(
            display_name(Some(&format!("a{c}b")), "s"),
            "ab",
            "U+{:04X} is dropped",
            c as u32
        );
    }
    for c in KEPT {
        assert_eq!(
            display_name(Some(&format!("a{c}b")), "s"),
            format!("a{c}b"),
            "U+{:04X} is kept",
            c as u32
        );
    }
}

/// b4b, c1b: a deletion, a Start over, a deletion of the old cloud space and a Start in this browser need a fresh sign-in; an
/// ordinary or a desktop's sign-in does not.
#[test]
fn the_fresh_intents_name_their_account() {
    let id = AccountId([4; 16]);
    for intent in [
        Intent::Delete(id),
        Intent::StartOver(id),
        Intent::DeleteOld(id),
        Intent::Found(id),
    ] {
        assert_eq!(intent.fresh_account(), Some(id), "{intent:?}");
    }
    assert_eq!(Intent::SignIn.fresh_account(), None);
    let app = Intent::App {
        port: 1,
        state: [0; 32],
        challenge: [0; 32],
    };
    assert_eq!(app.fresh_account(), None);
}
