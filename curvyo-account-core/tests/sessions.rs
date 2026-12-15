//! The sessions (plan task B1.1, criteria 26 and 27): their lifetime, the admin window and the
//! text of `sessions.json`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::{
    ADMIN_WINDOW, AccountId, LAST_USE_STEP, SESSION_ABSOLUTE, SESSION_IDLE,
    SESSIONS_PER_ACCOUNT_MAX, Seconds, Secret, Session, SessionKind, Sessions, SessionsFileError,
    TokenHash, UnixTime, decode_sessions, encode_sessions,
};

const EMPTY: &str = include_str!("fixtures/sessions_v1_empty.json");
const TWO: &str = include_str!("fixtures/sessions_v1_two.json");
/// 2026-12-14 08:00:00 UTC.
const T: UnixTime = UnixTime(1_797_235_200);

const MARC: AccountId = AccountId([
    0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
]);

fn token(first: u8) -> Secret {
    Secret(std::array::from_fn(|i| first + u8::try_from(i).unwrap()))
}

fn session(first: u8, now: UnixTime, admin: bool) -> Session {
    Session::new(token(first).hash(), MARC, SessionKind::Browser, now, admin)
}

#[test]
fn the_constants_are_the_decided_ones() {
    assert_eq!(SESSION_IDLE, Seconds(7 * 86_400));
    assert_eq!(SESSION_ABSOLUTE, Seconds(30 * 86_400));
    assert_eq!(LAST_USE_STEP, Seconds(3_600));
    assert_eq!(ADMIN_WINDOW, Seconds(12 * 3_600));
    assert_eq!(SESSIONS_PER_ACCOUNT_MAX, 100);
}

/// Criterion 26: idle 7 days, absolute 30 days, each to the second.
#[test]
fn a_session_ends_by_idleness_and_by_age() {
    let mut s = session(0, T, false);
    assert!(s.live(T));
    assert!(s.live(T.plus(Seconds(SESSION_IDLE.0 - 1))));
    assert!(
        !s.live(T.plus(SESSION_IDLE)),
        "idle: seven days without use"
    );
    // Used every day it still ends 30 days after the sign-in.
    let mut now = T;
    while now.since(T) < Seconds(SESSION_ABSOLUTE.0 - 86_400) {
        now = now.plus(Seconds(86_400));
        assert!(s.live(now));
        s.touch(now);
    }
    assert!(s.live(T.plus(Seconds(SESSION_ABSOLUTE.0 - 3_600))));
    assert!(!s.live(T.plus(SESSION_ABSOLUTE)), "absolute: thirty days");
}

/// The stored last use is rounded down to the hour, so the file is rewritten at most hourly.
#[test]
fn a_use_moves_the_stored_last_use_at_most_once_an_hour() {
    let mut s = session(0, T.plus(Seconds(1_000)), false);
    assert_eq!(s.last_use, T, "rounded down at sign-in");
    assert!(
        !s.touch(T.plus(Seconds(3_599))),
        "same hour: nothing to write"
    );
    assert_eq!(s.last_use, T);
    assert!(s.touch(T.plus(Seconds(3_600))), "next hour: written");
    assert_eq!(s.last_use, T.plus(Seconds(3_600)));
    assert!(!s.touch(T), "never moves back");
    assert_eq!(s.last_use, T.plus(Seconds(3_600)));
}

/// ADR k68q note 2026-12-14 decision 3: 12 hours from the sign-in, and only in the process that
/// signed in; a restart drops every right.
#[test]
fn admin_rights_last_twelve_hours_and_end_at_a_restart() {
    let started = T.plus(Seconds(0));
    let s = session(0, T, true);
    assert_eq!(s.admin_until, Some(T.plus(ADMIN_WINDOW)));
    assert!(s.admin(T, started));
    assert!(s.admin(T.plus(Seconds(ADMIN_WINDOW.0 - 1)), started));
    assert!(
        !s.admin(T.plus(ADMIN_WINDOW), started),
        "twelve hours are over"
    );
    let restarted = T.plus(Seconds(1));
    assert!(
        !s.admin(T.plus(Seconds(60)), restarted),
        "a later start drops the right"
    );
    assert!(
        !session(1, T, false).admin(T, started),
        "no window, no right"
    );
    let early = Session {
        admin_until: Some(UnixTime(5)),
        ..session(2, T, false)
    };
    assert!(
        !early.admin(UnixTime(1), started),
        "a stored time before the start"
    );
}

#[test]
fn the_oldest_session_goes_at_the_hundred_and_first() {
    let mut sessions = Sessions::default();
    for n in 0..100_u8 {
        let gone = sessions.insert(
            session(n, T.plus(Seconds(u64::from(n))), false),
            T.plus(Seconds(200)),
        );
        assert_eq!(gone.len(), 0);
    }
    assert_eq!(sessions.count(&MARC, T.plus(Seconds(200))), 100);
    let gone = sessions.insert(
        session(200, T.plus(Seconds(150)), false),
        T.plus(Seconds(200)),
    );
    assert_eq!(gone, vec![token(0).hash()]);
    assert_eq!(sessions.count(&MARC, T.plus(Seconds(200))), 100);
    let other = Session::new(
        token(99).hash(),
        AccountId([7; 16]),
        SessionKind::Browser,
        T,
        false,
    );
    assert!(
        sessions.insert(other, T).is_empty(),
        "another account has its own limit"
    );
}

#[test]
fn ended_sessions_are_dropped_and_sign_out_removes_one_or_all() {
    let mut sessions = Sessions::default();
    sessions.insert(session(0, T, false), T);
    sessions.insert(session(1, T.plus(Seconds(100_000)), false), T);
    let later = T.plus(SESSION_IDLE).plus(Seconds(50_000));
    assert_eq!(sessions.drop_ended(later), 1, "the first ended idle");
    assert_eq!(sessions.len(), 1);
    assert!(sessions.live(&token(1).hash(), later).is_some());
    assert!(sessions.live(&token(0).hash(), later).is_none());
    sessions.insert(session(2, later, false), later);
    assert!(sessions.remove(&token(2).hash()));
    assert!(!sessions.remove(&token(2).hash()));
    sessions.insert(session(3, later, false), later);
    assert_eq!(sessions.remove_account(&MARC), 2);
    assert!(sessions.is_empty());
}

#[test]
fn the_empty_sessions_are_the_golden_file() {
    assert_eq!(encode_sessions(&Sessions::default()), EMPTY);
    assert!(decode_sessions(EMPTY).unwrap().is_empty());
}

#[test]
fn two_sessions_are_the_golden_file_sorted_by_hash() {
    let mut sessions = Sessions::default();
    let ben = AccountId::parse("ffeeddccbbaa99887766554433221100").unwrap();
    let mut second = Session::new(token(32).hash(), ben, SessionKind::Browser, T, false);
    second.created = UnixTime(T.0 - 3_600);
    // Inserted in the reverse order of the file: the text is sorted by hash.
    sessions.insert(second, T);
    sessions.insert(session(0, T, true), T);
    let text = encode_sessions(&sessions);
    assert_eq!(text, TWO);
    let read = decode_sessions(&text).unwrap();
    assert_eq!(read, sessions);
    assert!(read.live(&token(0).hash(), T).is_some());
    assert_eq!(
        read.live(&token(0).hash(), T).unwrap().admin_until,
        Some(UnixTime(T.0 + 43_200))
    );
}

#[test]
fn a_sessions_file_that_is_not_valid_is_refused() {
    let with = |replaced: &str, by: &str| {
        assert!(TWO.contains(replaced), "{replaced}");
        TWO.replacen(replaced, by, 1)
    };
    let first_hash = token(0).hash().to_string();
    for text in [
        with("\"browser\"", "\"device\""),
        // An app session never holds admin rights; the first record has some.
        with("\"browser\"", "\"app\""),
        with("\"format\": 1,", "\"format\": 1, \"x\": 1,"),
        with("\"created\": 1797235200", "\"created\": -5"),
        with("\"admin_until\": 1797278400", "\"admin_until\": \"soon\""),
        with(&first_hash, &first_hash.to_ascii_uppercase()),
        with("      \"kind\": \"browser\",\n", ""),
        // The second record named by the first one's hash.
        with(&token(32).hash().to_string(), &first_hash),
    ] {
        assert!(
            matches!(decode_sessions(&text), Err(SessionsFileError::Damaged(_))),
            "{text}"
        );
    }
    assert_eq!(
        decode_sessions(&with("\"format\": 1", "\"format\": 2")),
        Err(SessionsFileError::Format(2))
    );
    assert!(TokenHash::parse(&first_hash).is_some());
}

/// A restart in the same second as the sign-in still drops the right (criterion 111), and the
/// sessions of an account the config no longer serves go.
#[test]
fn ending_admin_rights_and_dropping_accounts_work_on_the_whole_table() {
    let mut sessions = Sessions::default();
    let now = T.plus(Seconds(10));
    sessions.insert(session(1, T, true), now);
    let other = AccountId([9; 16]);
    sessions.insert(
        Session::new(token(2).hash(), other, SessionKind::Browser, T, false),
        now,
    );
    let started = now.plus(Seconds(1));
    assert_eq!(sessions.end_admin_rights(started), 1);
    assert_eq!(
        sessions.end_admin_rights(started),
        0,
        "nothing changes twice"
    );
    assert!(
        sessions
            .iter()
            .all(|s| !s.admin(now, started) && s.admin_until.is_none_or(|u| u == started))
    );
    assert_eq!(sessions.retain_accounts(|account| *account != MARC), 1);
    assert_eq!(sessions.iter().count(), 1);
}

/// `/api/me`'s admin word: `active` now, `renew` after the window or a restart, `none` never.
#[test]
fn the_admin_state_is_active_renew_or_none() {
    use curvyo_account_core::AdminState;
    let mut sessions = Sessions::default();
    let admin = session(1, T, true);
    let plain = session(2, T, false);
    let (admin_hash, plain_hash) = (admin.hash, plain.hash);
    sessions.insert(admin, T);
    sessions.insert(plain, T);
    let state = |sessions: &Sessions, hash, now, started| {
        sessions.live(&hash, now).unwrap().admin_state(now, started)
    };
    assert_eq!(state(&sessions, admin_hash, T, T), AdminState::Active);
    assert_eq!(state(&sessions, plain_hash, T, T), AdminState::None);
    let late = T.plus(ADMIN_WINDOW);
    assert_eq!(state(&sessions, admin_hash, late, T), AdminState::Renew);
    let restarted = T.plus(Seconds(10));
    sessions.end_admin_rights(restarted);
    assert_eq!(
        state(&sessions, admin_hash, restarted, restarted),
        AdminState::Renew
    );
    assert_eq!(
        state(&sessions, plain_hash, restarted, restarted),
        AdminState::None
    );
    assert_eq!(AdminState::Active.word(), "active");
    assert_eq!(AdminState::Renew.word(), "renew");
    assert_eq!(AdminState::None.word(), "none");
}
