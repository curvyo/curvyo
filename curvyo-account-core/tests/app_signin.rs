//! Plan task B3.1, criterion 40 (b, c, f): the desktop sign-in's one-time codes, the PKCE check,
//! the start's query, the loopback address, sessions of kind `app` and their audit lines.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::app_code::{APP_CODE_LIFETIME, APP_CODES_MAX, AppCodes};
use curvyo_account_core::app_signin::{
    LOOPBACK_PATH, Outcome, StartQuery, loopback_location, s256,
};
use curvyo_account_core::audit::{Event, Failure, line};
use curvyo_account_core::{
    AccountId, ProviderId, Reference, Seconds, Secret, Session, SessionKind, Sessions, UnixTime,
    decode_sessions, encode_sessions,
};

const APP_FILE: &str = include_str!("fixtures/sessions_v1_app.json");
/// 2026-12-14 08:00:00 UTC.
const T: UnixTime = UnixTime(1_797_235_200);
const MARC: AccountId = AccountId([
    0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
]);

fn secret(first: u8) -> Secret {
    Secret(std::array::from_fn(|i| first + u8::try_from(i).unwrap()))
}

/// RFC 7636 appendix B.
#[test]
fn s256_is_the_sha256_of_the_verifier_text_rfc_7636() {
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
    assert_eq!(Secret(s256(verifier)).to_text(), challenge);
    // Not the hash of the 32 decoded bytes, which is what `Secret::hash` is.
    let decoded = Secret::from_text(verifier).unwrap();
    assert_ne!(decoded.hash().0, s256(verifier));
}

fn issued(codes: &mut AppCodes, code: &Secret, verifier: &Secret, at: UnixTime) {
    codes
        .issue(code, MARC, s256(&verifier.to_text()), at)
        .unwrap();
}

#[test]
fn a_code_is_redeemed_once_with_its_verifier() {
    let (code, verifier) = (secret(1), secret(40));
    let mut codes = AppCodes::default();
    issued(&mut codes, &code, &verifier, T);
    assert_eq!(
        codes.redeem(&code.to_text(), &verifier.to_text(), T.plus(Seconds(5))),
        Some(MARC)
    );
    assert_eq!(codes.redeem(&code.to_text(), &verifier.to_text(), T), None);
    assert!(codes.is_empty());
}

#[test]
fn a_wrong_verifier_uses_the_code_up() {
    let (code, verifier) = (secret(1), secret(40));
    let mut codes = AppCodes::default();
    issued(&mut codes, &code, &verifier, T);
    assert_eq!(
        codes.redeem(&code.to_text(), &secret(41).to_text(), T),
        None
    );
    assert_eq!(codes.redeem(&code.to_text(), &verifier.to_text(), T), None);
}

#[test]
fn a_code_lives_sixty_seconds_to_the_second() {
    assert_eq!(APP_CODE_LIFETIME, Seconds(60));
    let (code, verifier) = (secret(1), secret(40));
    for (after, ok) in [(59, true), (60, false), (61, false)] {
        let mut codes = AppCodes::default();
        issued(&mut codes, &code, &verifier, T);
        let got = codes.redeem(&code.to_text(), &verifier.to_text(), T.plus(Seconds(after)));
        assert_eq!(got.is_some(), ok, "after {after} s");
    }
}

#[test]
fn malformed_and_unknown_codes_and_verifiers_fail_alike() {
    let (code, verifier) = (secret(1), secret(40));
    let mut codes = AppCodes::default();
    issued(&mut codes, &code, &verifier, T);
    for (c, v) in [
        ("", ""),
        ("short", "short"),
        (&secret(2).to_text(), &verifier.to_text()),
        (&code.to_text(), ""),
        (&code.to_text(), &format!("{}=", &verifier.to_text()[..42])),
    ] {
        assert_eq!(codes.redeem(c, v, T), None, "{c} {v}");
    }
}

#[test]
fn at_most_ten_thousand_codes_and_the_expired_make_room() {
    assert_eq!(APP_CODES_MAX, 10_000);
    let verifier = secret(40);
    let mut codes = AppCodes::default();
    for n in 0..APP_CODES_MAX {
        let mut bytes = [0_u8; 32];
        bytes[..8].copy_from_slice(&(n as u64).to_be_bytes());
        issued(&mut codes, &Secret(bytes), &verifier, T);
    }
    let late = Secret([0xee; 32]);
    assert!(
        codes
            .issue(&late, MARC, s256(&verifier.to_text()), T)
            .is_err()
    );
    // A minute later every one has expired and is dropped at the next issue.
    codes
        .issue(&late, MARC, s256(&verifier.to_text()), T.plus(Seconds(60)))
        .unwrap();
    assert_eq!(codes.len(), 1);
}

fn start_query(port: &str) -> String {
    format!(
        "provider=test&app={port}&state={}&challenge={}",
        secret(1).to_text(),
        secret(2).to_text()
    )
}

#[test]
fn a_start_query_has_exactly_four_keys_in_any_order() {
    let parsed = StartQuery::parse(&start_query("41234")).unwrap();
    assert_eq!(parsed.provider, ProviderId::new("test").unwrap());
    assert_eq!(parsed.port, 41234);
    assert_eq!(parsed.state, secret(1).0);
    assert_eq!(parsed.challenge, secret(2).0);
    let reversed = format!(
        "challenge={}&state={}&app=1024&provider=test",
        secret(2).to_text(),
        secret(1).to_text()
    );
    assert_eq!(StartQuery::parse(&reversed).unwrap().port, 1024);
    assert_eq!(
        StartQuery::parse(&start_query("65535")).unwrap().port,
        65535
    );
}

#[test]
fn a_start_query_that_is_not_exact_is_refused() {
    let good = start_query("41234");
    let (s, c) = (secret(1).to_text(), secret(2).to_text());
    let bad = [
        String::new(),
        start_query("1023"),
        start_query("65536"),
        start_query("041234"),
        start_query("+41234"),
        start_query("-1"),
        start_query("4123x"),
        start_query(""),
        format!("{good}&extra=1"),
        format!("{good}&app=41235"),
        good.replace("provider=test&", ""),
        good.replace("provider=test", "provider=Test"),
        good.replace("provider=test", "provider=%74est"),
        good.replace(&s, &format!("{}=", &s[..42])),
        good.replace(&c, &c[..42]),
        // Stray bits in the last character: not the canonical text of any 32 bytes.
        good.replace(&s, &format!("{}B", &s[..42])),
        format!("{good}&"),
        good.replace('&', ";"),
    ];
    for query in bad {
        assert_eq!(StartQuery::parse(&query), None, "{query}");
    }
}

#[test]
fn the_loopback_address_is_127_0_0_1_and_carries_only_our_words() {
    let state = secret(1);
    let code = secret(9);
    let at = |outcome: &Outcome<'_>| loopback_location(41234, &state.0, "test", outcome);
    let head = format!(
        "http://127.0.0.1:41234{LOOPBACK_PATH}?state={}&outcome=",
        state.to_text()
    );
    assert_eq!(
        at(&Outcome::Ok(&code)),
        format!("{head}ok&provider=test&code={}", code.to_text())
    );
    let reference = Reference::parse("a7k2").unwrap();
    assert_eq!(
        at(&Outcome::Refused(reference)),
        format!("{head}refused&provider=test&ref=A7K2")
    );
    assert_eq!(
        at(&Outcome::Throttled(30)),
        format!("{head}throttled&provider=test&wait=30")
    );
    assert_eq!(
        at(&Outcome::Unreachable),
        format!("{head}unreachable&provider=test")
    );
    assert_eq!(
        at(&Outcome::Incomplete),
        format!("{head}incomplete&provider=test")
    );
    assert_eq!(
        loopback_location(41234, &state.0, "", &Outcome::Incomplete),
        format!("{head}incomplete&provider=")
    );
}

#[test]
fn an_app_session_is_never_admin_and_has_its_word_in_the_file() {
    let browser = Session::new(secret(0).hash(), MARC, SessionKind::Browser, T, true);
    let app = Session::new(secret(32).hash(), MARC, SessionKind::App, T, true);
    assert!(browser.admin_until.is_some());
    assert_eq!(app.admin_until, None);
    let mut sessions = Sessions::default();
    sessions.insert(app, T);
    sessions.insert(browser, T);
    let text = encode_sessions(&sessions);
    assert_eq!(text, APP_FILE);
    assert_eq!(decode_sessions(&text).unwrap(), sessions);
}

#[test]
fn an_app_session_in_the_file_with_admin_rights_is_refused() {
    let text = APP_FILE.replacen("\"admin_until\": null", "\"admin_until\": 5", 1);
    assert_ne!(text, APP_FILE);
    assert!(decode_sessions(&text).is_err());
}

#[test]
fn the_audit_lines_of_a_desktop_sign_in_and_a_revoke() {
    let source = "192.0.2.7".parse().unwrap();
    let provider = ProviderId::new("test").unwrap();
    let id = "00112233445566778899aabbccddeeff";
    let at = "2026-12-14T08:00:00Z event=";
    let signin = Event::SigninApp {
        account: MARC,
        provider,
        source,
    };
    assert_eq!(
        line(T, &signin),
        format!("{at}signin account={id} provider=test source=192.0.2.7 kind=app\n")
    );
    let revoked = Event::SessionRevoked {
        account: MARC,
        source,
        kind: SessionKind::App,
    };
    assert_eq!(
        line(T, &revoked),
        format!("{at}session-revoked account={id} source=192.0.2.7 kind=app\n")
    );
    let failed = Event::SigninFailed {
        provider: None,
        source,
        reason: Failure::Code,
    };
    assert_eq!(
        line(T, &failed),
        format!("{at}signin-failed provider=- source=192.0.2.7 reason=code\n")
    );
}

// --- B3.2: the app's ends of the wire -------------------------------------------------------

use curvyo_account_core::app_signin::{Landing, parse_loopback};

fn start() -> StartQuery {
    StartQuery {
        provider: ProviderId::new("keycloak").unwrap(),
        port: 41_234,
        state: secret(2).0,
        challenge: s256(&secret(40).to_text()),
    }
}

#[test]
fn the_built_start_query_is_read_back_by_the_servers_parser() {
    let built = start().to_query();
    assert_eq!(StartQuery::parse(&built), Some(start()));
    assert!(
        built.starts_with("provider=keycloak&app=41234&state="),
        "{built}"
    );
    assert!(!built.contains(['%', '+']));
}

fn head(target: &str) -> String {
    format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:41234\r\nUser-Agent: x\r\n\r\n")
}

fn location_of(outcome: &Outcome<'_>) -> String {
    let url = loopback_location(41_234, &secret(2).0, "keycloak", outcome);
    url.strip_prefix("http://127.0.0.1:41234")
        .unwrap()
        .to_owned()
}

#[test]
fn every_outcome_the_server_builds_is_read_back_by_the_app() {
    let state = secret(2).0;
    let code = secret(7);
    let reference = Reference::parse("K7QD").unwrap();
    let cases = [
        (Outcome::Ok(&code), Landing::Ok(code.clone())),
        (Outcome::Refused(reference), Landing::Refused(reference)),
        (Outcome::Unreachable, Landing::Unreachable),
        (Outcome::Throttled(240), Landing::Throttled(240)),
        (Outcome::Incomplete, Landing::Incomplete),
    ];
    for (outcome, landing) in cases {
        let read = parse_loopback(&head(&location_of(&outcome)), &state).unwrap();
        assert_eq!(read.landing, landing);
        assert_eq!(read.provider, "keycloak");
    }
    // A throttled callback of the server has an empty provider.
    let url = loopback_location(41_234, &state, "", &Outcome::Throttled(5));
    let target = url.strip_prefix("http://127.0.0.1:41234").unwrap();
    assert_eq!(parse_loopback(&head(target), &state).unwrap().provider, "");
}

#[test]
fn anything_that_is_not_this_sign_ins_answer_is_ignored() {
    let state = secret(2).0;
    let good = location_of(&Outcome::Ok(&secret(7)));
    assert!(parse_loopback(&head(&good), &state).is_some());
    // another state, none, another path, another method, another version, extra and doubled keys
    let other = loopback_location(41_234, &secret(3).0, "keycloak", &Outcome::Incomplete);
    let other = other.strip_prefix("http://127.0.0.1:41234").unwrap();
    for bad in [
        head(other),
        head("/curvyo-signin?outcome=incomplete&provider=x"),
        head("/favicon.ico"),
        head("/"),
        head(&good.replace("/curvyo-signin", "/curvyo-signin/")),
        head(&format!("{good}&x=1")),
        head(&format!("{good}&state={}", secret(2).to_text())),
        head(&good.replace("outcome=ok", "outcome=weird")),
        head(&good.replace("outcome=ok", "outcome=incomplete")),
        head(&good.replace("&code=", "&code=%41")),
        head(&good.replace("provider=keycloak", "provider=Key Cloak")),
        head(&good).replace("GET", "POST"),
        head(&good).replace("HTTP/1.1", "HTTP/9"),
        head("/curvyo-signin?outcome=refused&provider=a&ref=k7qd&state=x"),
        String::new(),
        "GET".to_owned(),
        "\u{0}\u{1}".to_owned(),
    ] {
        assert_eq!(parse_loopback(&bad, &state), None, "{bad:?}");
    }
}

#[test]
fn the_landing_never_shows_the_code_when_printed() {
    let read = parse_loopback(&head(&location_of(&Outcome::Ok(&secret(7)))), &secret(2).0).unwrap();
    assert!(!format!("{read:?}").contains(&secret(7).to_text()));
}
