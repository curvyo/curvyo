//! The key rules, the refused list and the audit lines (plan task B1.1, criteria 22, 39, 111).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::net::IpAddr;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use curvyo_account_core::audit::{Actor, DeleteRefusal, Event, Failure, FreshAct, Limit, line};
use curvyo_account_core::jwks::{JWKS_REFRESH_MIN, JwksRefresh, jwk_allowed};
use curvyo_account_core::links_file::{BackupRef, LinkKind, RoomRef};
use curvyo_account_core::refused::{REFUSED_KEPT, REFUSED_WINDOW, Reason, RefusedList};
use curvyo_account_core::{AccountId, ProviderId, Reference, Seconds, SettingKey, UnixTime};
use serde_json::json;

const T: UnixTime = UnixTime(1_797_235_200);

fn rsa(bits: usize, zeros: usize) -> serde_json::Value {
    let mut n = vec![0_u8; zeros];
    n.push(0x80);
    n.extend(std::iter::repeat_n(0xab, bits / 8 - 1));
    json!({"kty": "RSA", "n": URL_SAFE_NO_PAD.encode(n), "e": "AQAB"})
}

/// ADR k68q decision 8: RSA of at least 2,048 bits after leading zeros, EC on P-256, nothing else.
#[test]
fn only_strong_rsa_and_p256_keys_are_used() {
    assert!(jwk_allowed(&rsa(2048, 0)));
    assert!(
        jwk_allowed(&rsa(2048, 3)),
        "leading zero bytes do not count"
    );
    assert!(jwk_allowed(&rsa(4096, 0)));
    assert!(!jwk_allowed(&rsa(1024, 0)));
    assert!(!jwk_allowed(&rsa(2040, 0)), "2040 bits");
    assert!(!jwk_allowed(&rsa(2048, 0)["n"].clone()), "not a key at all");
    // 0x7f first byte: 2047 bits.
    let mut n = vec![0x7f];
    n.extend([0xab; 255]);
    assert!(!jwk_allowed(
        &json!({"kty": "RSA", "n": URL_SAFE_NO_PAD.encode(n)})
    ));
    assert!(jwk_allowed(
        &json!({"kty": "EC", "crv": "P-256", "x": "x", "y": "y"})
    ));
    for dropped in [
        json!({"kty": "EC", "crv": "P-384"}),
        json!({"kty": "EC", "crv": "P-521"}),
        json!({"kty": "EC"}),
        json!({"kty": "OKP", "crv": "Ed25519"}),
        json!({"kty": "oct", "k": "AAAA"}),
        json!({"kty": "RSA"}),
        json!({"kty": "RSA", "n": "!!"}),
        json!({"kty": "RSA", "n": ""}),
        json!({"kty": 5}),
        json!({}),
        json!(null),
    ] {
        assert!(!jwk_allowed(&dropped), "{dropped}");
    }
}

/// ADR k68q decision 8 item 7: an unknown `kid` fetches the key set again, at most every 5 minutes (the fetch at discovery is
/// not counted: the first unknown `kid` after the start fetches once more, build notes of b1).
#[test]
fn an_unknown_kid_refetches_at_most_once_in_five_minutes() {
    assert_eq!(JWKS_REFRESH_MIN, Seconds(300));
    let mut refresh = JwksRefresh::default();
    assert!(refresh.allow(T), "never fetched: allowed");
    assert!(!refresh.allow(T.plus(Seconds(299))));
    assert!(refresh.allow(T.plus(Seconds(300))));
    assert!(!refresh.allow(T.plus(Seconds(301))));
}

fn who(name: &str) -> (ProviderId, String, String) {
    (
        ProviderId::new("kc").unwrap(),
        name.to_owned(),
        format!("sub-{name}"),
    )
}

fn counted(n: usize) -> impl FnMut() -> [u8; 3] {
    let mut n = n;
    move || {
        n += 1;
        [
            0,
            u8::try_from(n >> 8 & 0xff).unwrap(),
            u8::try_from(n & 0xff).unwrap(),
        ]
    }
}

/// ADR k68q note 2026-12-14 decision 3: the last 20 of the last 24 hours, newest first.
#[test]
fn the_refused_list_keeps_twenty_for_a_day_newest_first() {
    assert_eq!((REFUSED_KEPT, REFUSED_WINDOW), (20, Seconds(86_400)));
    let mut list = RefusedList::default();
    let mut draw = counted(0);
    for n in 0..25 {
        list.record(
            T.plus(Seconds(n)),
            who(&format!("p{n}")),
            Reason::NoAccount,
            &mut draw,
        );
    }
    let listed = list.list(T.plus(Seconds(30)));
    assert_eq!(listed.len(), 20);
    assert_eq!(listed[0].display_name, "p24");
    assert_eq!(listed[19].display_name, "p5");
    assert_eq!(listed[0].subject, "sub-p24");
    // Entries older than a day leave the view and are not kept.
    let day = T.plus(Seconds(86_400 + 12));
    assert_eq!(
        list.list(day).len(),
        12,
        "p13 to p24: p12 is exactly a day old and gone"
    );
    assert_eq!(list.list(T.plus(Seconds(86_400 + 40))).len(), 0);
    list.record(
        T.plus(Seconds(200_000)),
        who("late"),
        Reason::Full,
        &mut draw,
    );
    assert_eq!(list.list(T.plus(Seconds(200_001))).len(), 1);
}

#[test]
fn a_reference_is_redrawn_on_a_clash_with_a_listed_one() {
    let mut list = RefusedList::default();
    let mut script = vec![[0_u8, 0, 1], [0, 0, 1], [0, 0, 1], [0, 0, 0x20]].into_iter();
    let mut draw = || script.next().unwrap();
    let first = list.record(T, who("a"), Reason::Group, &mut draw);
    assert_eq!(first, Reference::from_entropy([0, 0, 1]));
    let second = list.record(T, who("b"), Reason::EmailDomain, &mut draw);
    assert_eq!(
        second,
        Reference::from_entropy([0, 0, 0x20]),
        "the clashing draws are skipped"
    );
    assert_ne!(first, second);
    let listed = list.list(T);
    assert_eq!(listed[0].reason, Reason::EmailDomain);
    assert_eq!(listed[1].reference, first);
}

#[test]
fn a_reason_has_its_word() {
    for (reason, word) in [
        (Reason::NoAccount, "no-account"),
        (Reason::EmailDomain, "email-domain"),
        (Reason::Group, "group"),
        (Reason::Full, "full"),
        (Reason::Disabled, "disabled"),
    ] {
        assert_eq!(reason.word(), word);
        assert_eq!(Reason::from_word(word), Some(reason));
    }
    assert_eq!(Reason::from_word("gone"), None);
}

/// Every event once, in the order of the golden file.
fn events() -> Vec<Event> {
    let marc = AccountId::parse("00112233445566778899aabbccddeeff").unwrap();
    let ben = AccountId::parse("ffeeddccbbaa99887766554433221100").unwrap();
    let kc = || ProviderId::new("keycloak").unwrap();
    let ak = || ProviderId::new("authentik").unwrap();
    let v4 = |last: u8| -> IpAddr { format!("203.0.113.{last}").parse().unwrap() };
    let reference = |text: &str| Reference::parse(text).unwrap();
    vec![
        Event::Signin {
            account: marc,
            provider: kc(),
            source: v4(7),
        },
        Event::AccountCreated {
            account: ben,
            provider: ak(),
            source: "2001:db8::1".parse().unwrap(),
        },
        Event::SigninRefused {
            provider: kc(),
            source: v4(7),
            reason: Reason::NoAccount,
            reference: reference("K7QD"),
        },
        Event::SigninRefused {
            provider: ak(),
            source: v4(8),
            reason: Reason::EmailDomain,
            reference: reference("R2XW"),
        },
        Event::SigninRefused {
            provider: kc(),
            source: v4(9),
            reason: Reason::Group,
            reference: reference("0123"),
        },
        Event::SigninRefused {
            provider: kc(),
            source: v4(9),
            reason: Reason::Full,
            reference: reference("zzzz"),
        },
        Event::SigninFailed {
            provider: Some(kc()),
            source: v4(7),
            reason: Failure::State,
        },
        Event::SigninFailed {
            provider: None,
            source: v4(7),
            reason: Failure::NoTransaction,
        },
        Event::SigninThrottled {
            source: v4(7),
            reason: Limit::Starts,
        },
        Event::SigninThrottled {
            source: v4(7),
            reason: Limit::Callbacks,
        },
        Event::Signout {
            account: marc,
            source: v4(7),
        },
        Event::SignoutEverywhere {
            account: marc,
            source: v4(7),
        },
        Event::SettingsSet {
            key: SettingKey::Login,
            by: Actor::Operator,
        },
    ]
}

/// The events of slice b2, in the order of the golden file after the first twelve.
fn b2_events() -> Vec<Event> {
    let marc = AccountId::parse("00112233445566778899aabbccddeeff").unwrap();
    let kc = || ProviderId::new("keycloak").unwrap();
    let v4 = |last: u8| -> IpAddr { format!("203.0.113.{last}").parse().unwrap() };
    let reference = |text: &str| Reference::parse(text).unwrap();
    vec![
        Event::SettingsSet {
            key: SettingKey::GraceDays,
            by: Actor::Operator,
        },
        Event::SettingsSet {
            key: SettingKey::GraceEnd,
            by: Actor::Account(AccountId::parse("77777777777777777777777777777777").unwrap()),
        },
        Event::RoomLinked {
            account: marc,
            room: RoomRef([0x0a; 16]),
            kind: LinkKind::Group,
        },
        Event::RoomLinked {
            account: marc,
            room: RoomRef([0xb0; 16]),
            kind: LinkKind::Room,
        },
        Event::AccountDisabled {
            account: marc,
            by: Actor::Operator,
        },
        Event::AccountEnabled {
            account: marc,
            by: Actor::Account(AccountId([0x77; 16])),
        },
        Event::AccountQuota {
            account: marc,
            by: Actor::Operator,
        },
        Event::SigninRefused {
            provider: kc(),
            source: v4(9),
            reason: Reason::Disabled,
            reference: reference("k7qd"),
        },
        Event::AccountDeleted {
            account: marc,
            by: Actor::Account(AccountId([0x77; 16])),
        },
        Event::AccountDeleted {
            account: marc,
            by: Actor::Operator,
        },
        Event::AccountDeleteRefused {
            account: marc,
            provider: kc(),
            source: v4(7),
            reason: DeleteRefusal::NotFresh,
        },
        Event::AccountDeleteRefused {
            account: marc,
            provider: kc(),
            source: v4(7),
            reason: DeleteRefusal::OtherAccount,
        },
        Event::AccountAllowed {
            account: marc,
            provider: kc(),
            reference: reference("k7qd"),
            by: Actor::Operator,
        },
        Event::BackupLinked {
            account: marc,
            backup: BackupRef([0xc3; 16]),
        },
    ]
}

/// The events of slice b4b (Start over and the old cloud space), after those of b2 and b4a.
fn b4b_events() -> Vec<Event> {
    let marc = AccountId::parse("00112233445566778899aabbccddeeff").unwrap();
    let kc = || ProviderId::new("keycloak").unwrap();
    vec![
        Event::StartedOver {
            account: marc,
            rooms: 3,
            backups: 1,
        },
        Event::OldSpaceDeleted {
            account: marc,
            rooms: 3,
            backups: 1,
        },
        Event::FreshSigninRefused {
            act: FreshAct::StartOver,
            account: marc,
            provider: kc(),
            source: "203.0.113.7".parse().unwrap(),
            reason: DeleteRefusal::NotFresh,
        },
        Event::FreshSigninRefused {
            act: FreshAct::DeleteOld,
            account: marc,
            provider: kc(),
            source: "2001:db8::1".parse().unwrap(),
            reason: DeleteRefusal::OtherAccount,
        },
    ]
}

/// The lines c1b added: a refused Start in this browser (criterion 133 e).
fn c1b_events() -> Vec<Event> {
    let marc = AccountId::parse("00112233445566778899aabbccddeeff").unwrap();
    [DeleteRefusal::NotFresh, DeleteRefusal::OtherAccount]
        .map(|reason| Event::FreshSigninRefused {
            act: FreshAct::Found,
            account: marc,
            provider: ProviderId::new("keycloak").unwrap(),
            source: "203.0.113.7".parse().unwrap(),
            reason,
        })
        .to_vec()
}

/// Criterion 39: the exact lines, keys in order, each ended by `\n`, nothing but fixed words,
/// hex, addresses and configured ids.
#[test]
fn the_audit_lines_are_the_golden_file() {
    let golden = include_str!("fixtures/audit_v1_lines.txt");
    let lines: String = [events(), b2_events(), b4b_events(), c1b_events()]
        .concat()
        .iter()
        .enumerate()
        .map(|(n, e)| line(T.plus(Seconds(n as u64)), e))
        .collect();
    assert_eq!(lines, golden);
    assert!(golden.lines().all(str::is_ascii));
}

#[test]
fn every_failure_reason_and_setting_key_has_its_word() {
    for (failure, word) in [
        (Failure::NoTransaction, "no-transaction"),
        (Failure::State, "state"),
        (Failure::Issuer, "issuer"),
        (Failure::ProviderError, "provider-error"),
        (Failure::Token, "token"),
        (Failure::IdToken, "id-token"),
        (Failure::Store, "store"),
    ] {
        assert_eq!(failure.word(), word);
    }
    for (key, word) in [
        (SettingKey::RoomQuota, "room_quota"),
        (SettingKey::TotalQuota, "total_quota"),
        (SettingKey::Login, "login"),
        (SettingKey::CreateOnFirstLogin, "create_on_first_login"),
        (SettingKey::GraceDays, "grace_days"),
        (SettingKey::GraceEnd, "grace_end"),
    ] {
        let text = line(
            T,
            &Event::SettingsSet {
                key,
                by: Actor::Operator,
            },
        );
        assert_eq!(
            text,
            format!("2026-12-14T08:00:00Z event=settings-set key={word} by=operator\n")
        );
    }
}

/// Allow (b2b): a listed reference is found in either case within the day, and the identity's
/// entries all go once it has an account.
#[test]
fn a_listed_reference_is_found_and_an_identity_is_removed_whole() {
    let mut list = RefusedList::default();
    let mut draw = counted(0);
    let first = list.record(T, who("ada"), Reason::NoAccount, &mut draw);
    let second = list.record(T.plus(Seconds(1)), who("ada"), Reason::NoAccount, &mut draw);
    let other = list.record(T.plus(Seconds(2)), who("bob"), Reason::Group, &mut draw);
    let found = list.find(&second, T.plus(Seconds(3))).unwrap();
    assert_eq!(found.display_name, "ada");
    assert_eq!(found.reason, Reason::NoAccount);
    assert!(list.find(&other, T.plus(Seconds(3))).is_some());
    assert!(
        list.find(&first, T.plus(REFUSED_WINDOW)).is_none(),
        "a day old"
    );
    let (provider, _, subject) = who("ada");
    assert_eq!(list.remove_identity(&provider, &subject), 2);
    assert!(list.find(&first, T.plus(Seconds(3))).is_none());
    assert!(list.find(&second, T.plus(Seconds(3))).is_none());
    assert!(list.find(&other, T.plus(Seconds(3))).is_some(), "bob stays");
}
