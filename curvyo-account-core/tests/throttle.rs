//! The throttle (plan task B1.1, criterion 27, ADR k68q note 2026-12-14 decision 9).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::throttle::{Gate, SOURCES_MAX, Start, Throttle};
use curvyo_account_core::{Seconds, Source, UnixTime};

const T: UnixTime = UnixTime(1_797_235_200);
const A: Source = Source([1; 16]);
const B: Source = Source([2; 16]);

fn at(seconds: u64) -> UnixTime {
    T.plus(Seconds(seconds))
}

#[test]
fn thirty_starts_a_minute_per_source_the_next_waits_for_the_oldest_to_leave() {
    let mut throttle = Throttle::default();
    for n in 0..30 {
        assert_eq!(throttle.start(A, at(n)), Start::Allowed, "{n}");
    }
    assert_eq!(
        throttle.start(A, at(30)),
        Start::Wait {
            wait: Seconds(30),
            first: true
        },
        "the first leaves at 60"
    );
    assert_eq!(
        throttle.start(A, at(59)),
        Start::Wait {
            wait: Seconds(1),
            first: false
        }
    );
    assert_eq!(
        throttle.start(B, at(30)),
        Start::Allowed,
        "another source has its own"
    );
    assert_eq!(
        throttle.start(A, at(60)),
        Start::Allowed,
        "the window slides"
    );
    assert_eq!(
        throttle.start(A, at(60)),
        Start::Wait {
            wait: Seconds(1),
            first: true
        },
        "the second leaves at 61, and a start allowed in between made this one the first of a new block"
    );
}

/// A refused start is not counted, so waiting out the wait is enough.
#[test]
fn a_refused_start_does_not_extend_the_wait() {
    let mut throttle = Throttle::default();
    for _ in 0..30 {
        throttle.start(A, at(0));
    }
    for n in 1..60 {
        assert!(matches!(throttle.start(A, at(n)), Start::Wait { .. }));
    }
    assert_eq!(throttle.start(A, at(60)), Start::Allowed);
}

fn fail(throttle: &mut Throttle, source: Source, now: UnixTime) {
    throttle.failed(source, now);
}

/// The 50th failure in a minute blocks 2 s, each next one doubles to 900 s at the 59th.
#[test]
fn the_fiftieth_failure_blocks_two_seconds_and_the_fifty_ninth_onwards_fifteen_minutes() {
    let mut throttle = Throttle::default();
    for _ in 0..49 {
        assert_eq!(throttle.gate(A, at(0)), Gate::Open);
        fail(&mut throttle, A, at(0));
    }
    assert_eq!(throttle.gate(A, at(0)), Gate::Open, "49 failures are free");
    fail(&mut throttle, A, at(0));
    assert_eq!(
        throttle.gate(A, at(0)),
        Gate::Blocked {
            wait: Seconds(2),
            first: true
        }
    );
    assert_eq!(
        throttle.gate(A, at(1)),
        Gate::Blocked {
            wait: Seconds(1),
            first: false
        },
        "audited once per block"
    );
    assert_eq!(
        throttle.gate(B, at(1)),
        Gate::Open,
        "another source is not blocked"
    );
    // Each failure after the wait doubles it.
    let mut now = at(2);
    let mut waits = Vec::new();
    for _ in 0..10 {
        assert_eq!(throttle.gate(A, now), Gate::Open, "the wait is over");
        fail(&mut throttle, A, now);
        let Gate::Blocked { wait, first } = throttle.gate(A, now) else {
            panic!("blocked");
        };
        assert!(first, "a new block is audited again");
        waits.push(wait.0);
        now = now.plus(wait);
    }
    assert_eq!(waits, [4, 8, 16, 32, 64, 128, 256, 512, 900, 900]);
}

/// Failures older than a minute leave the window; strikes stay until 30 minutes are quiet.
#[test]
fn the_window_slides_and_the_strikes_are_forgotten_after_a_quiet_half_hour() {
    let mut throttle = Throttle::default();
    for n in 0..49 {
        fail(&mut throttle, A, at(n));
    }
    assert_eq!(throttle.gate(A, at(48)), Gate::Open);
    // Spread over 49 s: all 49 still in the window at 59 s, so the 50th blocks.
    fail(&mut throttle, A, at(59));
    assert!(matches!(throttle.gate(A, at(59)), Gate::Blocked { .. }));
    // Spread over more than a minute, nothing blocks.
    let mut slow = Throttle::default();
    for n in 0..200 {
        fail(&mut slow, B, at(n * 2));
        assert_eq!(slow.gate(B, at(n * 2)), Gate::Open, "{n}");
    }
    // Quiet for 1,800 s: the strikes are forgotten, the next failure joins the window.
    let mut forgetful = Throttle::default();
    for _ in 0..51 {
        fail(&mut forgetful, A, at(0));
    }
    assert!(matches!(forgetful.gate(A, at(0)), Gate::Blocked { .. }));
    fail(&mut forgetful, A, at(1_799));
    assert!(
        matches!(forgetful.gate(A, at(1_799)), Gate::Blocked { .. }),
        "not yet quiet enough"
    );
    let mut quiet = Throttle::default();
    for _ in 0..51 {
        fail(&mut quiet, A, at(0));
    }
    fail(&mut quiet, A, at(1_800));
    assert_eq!(quiet.gate(A, at(1_800)), Gate::Open, "strikes forgotten");
}

#[test]
fn at_most_65536_sources_are_held_and_the_least_recent_is_dropped() {
    let mut throttle = Throttle::default();
    let source = |n: usize| {
        let mut bytes = [0_u8; 16];
        bytes[..8].copy_from_slice(&u64::try_from(n).unwrap().to_be_bytes());
        Source(bytes)
    };
    for n in 0..SOURCES_MAX {
        assert_eq!(
            throttle.start(source(n), at(u64::try_from(n % 50).unwrap())),
            Start::Allowed
        );
    }
    // One more: the least recent (source 0, seen at 0 s) makes room.
    assert_eq!(throttle.start(source(SOURCES_MAX), at(100)), Start::Allowed);
    // Source 0 is forgotten: it may start 30 more times at once.
    for _ in 0..30 {
        assert_eq!(throttle.start(source(0), at(100)), Start::Allowed);
    }
}
