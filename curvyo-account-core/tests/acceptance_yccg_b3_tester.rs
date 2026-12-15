//! Acceptance tests of the yccg sub-slice b3 at the core level (criterion 26 for sessions of kind
//! `app`, and the rule that an app session is never admin), written from
//! `specs/yccg-cloud/specification.md` before the implementation was read. Time is passed in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::{
    AccountId, LAST_USE_STEP, SESSION_ABSOLUTE, SESSION_IDLE, Secret, Session, SessionKind,
    UnixTime,
};

/// 2026-12-14 08:00:00 UTC.
const T: UnixTime = UnixTime(1_797_235_200);

const ACCOUNT: AccountId = AccountId([0x5a; 16]);

fn token(first: u8) -> Secret {
    Secret(std::array::from_fn(|i| {
        first.wrapping_add(u8::try_from(i).unwrap())
    }))
}

fn app(first: u8, now: UnixTime, admin: bool) -> Session {
    Session::new(token(first).hash(), ACCOUNT, SessionKind::App, now, admin)
}

/// Criterion 26, idle limit of an app session: 7 days, to the second.
#[test]
fn an_app_session_ends_by_idleness_after_seven_days_to_the_second() {
    let s = app(1, T, false);
    assert!(s.live(UnixTime(T.0 + SESSION_IDLE.0 - 1)));
    assert!(!s.live(UnixTime(T.0 + SESSION_IDLE.0)));
}

/// Criterion 26, absolute limit of an app session: 30 days, even when it is used every day.
#[test]
fn an_app_session_ends_by_age_after_thirty_days_even_when_used_daily() {
    let mut s = app(2, T, false);
    for day in 1..30_u64 {
        let now = UnixTime(T.0 + day * 86_400);
        assert!(s.live(now), "ended on day {day}");
        assert!(s.touch(now), "touch refused on day {day}");
    }
    let last = UnixTime(T.0 + SESSION_ABSOLUTE.0 - 1);
    assert!(s.live(last), "ended before 30 days");
    assert!(
        !s.live(UnixTime(T.0 + SESSION_ABSOLUTE.0)),
        "still live at 30 days"
    );
    assert_eq!(LAST_USE_STEP.0, 3_600);
}

/// Criterion 40 c and 26: an app session is never admin, even when it was made for a named admin.
#[test]
fn an_app_session_is_never_admin_even_for_a_named_admin() {
    let s = app(3, T, true);
    assert!(!s.admin(T, T), "an app session is admin");
    assert!(
        !s.admin(UnixTime(T.0 + 60), T),
        "an app session is admin a minute later"
    );
}
