//! The relay's limits against strangers (ADR 17n3 decision 6, criteria 8 to 10): unauthenticated
//! connections per source and in total, the time to admission, failed proofs per source, and the
//! record rate per room. Pure: the clock and an opaque source are passed in.

use std::collections::{BTreeMap, VecDeque};

use crate::frame::{ConnectionId, RefusalReason, RoomId};
use crate::time::Millis;

/// Unauthenticated connections one source may hold at once.
pub const UNAUTHENTICATED_PER_SOURCE: u32 = 16;
/// Unauthenticated connections the relay holds at once over every source.
pub const UNAUTHENTICATED_TOTAL: u32 = 512;
/// The time from accept to admission before an unauthenticated connection is closed.
pub const ADMISSION_MS: u64 = 10_000;
/// Failed proofs one source may make within [`FAILED_PROOF_WINDOW_MS`] before it is refused.
pub const FAILED_PROOFS: u32 = 30;
/// The window over which failed proofs are counted.
pub const FAILED_PROOF_WINDOW_MS: u64 = 60_000;
/// How long a source is refused after too many failed proofs.
pub const REFUSAL_MS: u64 = 60_000;
/// Records one room may store per second, sustained.
pub const RECORDS_PER_SECOND: u32 = 100;
/// Records one room may store in a burst above the sustained rate.
pub const RECORD_BURST: u32 = 1_000;

/// Where a connection comes from, opaque to the relay (the server passes the client address as
/// 16 bytes, an IPv4 address mapped into IPv6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Source(pub [u8; 16]);

/// The numbers of [`Limits`]; every one is a process setting with the default above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitConfig {
    /// See [`UNAUTHENTICATED_PER_SOURCE`].
    pub unauthenticated_per_source: u32,
    /// See [`UNAUTHENTICATED_TOTAL`].
    pub unauthenticated_total: u32,
    /// See [`ADMISSION_MS`].
    pub admission_ms: u64,
    /// See [`FAILED_PROOFS`].
    pub failed_proofs: u32,
    /// See [`FAILED_PROOF_WINDOW_MS`].
    pub failed_proof_window_ms: u64,
    /// See [`REFUSAL_MS`].
    pub refusal_ms: u64,
    /// See [`RECORDS_PER_SECOND`].
    pub records_per_second: u32,
    /// See [`RECORD_BURST`].
    pub record_burst: u32,
}

impl Default for LimitConfig {
    fn default() -> Self {
        Self {
            unauthenticated_per_source: UNAUTHENTICATED_PER_SOURCE,
            unauthenticated_total: UNAUTHENTICATED_TOTAL,
            admission_ms: ADMISSION_MS,
            failed_proofs: FAILED_PROOFS,
            failed_proof_window_ms: FAILED_PROOF_WINDOW_MS,
            refusal_ms: REFUSAL_MS,
            records_per_second: RECORDS_PER_SECOND,
            record_burst: RECORD_BURST,
        }
    }
}

/// A room's record bucket: tokens in thousandths, refilled with time.
#[derive(Debug, Clone, Copy)]
struct Bucket {
    milli_tokens: u64,
    at: Millis,
}

/// The limits' state.
#[derive(Debug, Default)]
pub struct Limits {
    config: LimitConfig,
    /// Unauthenticated connections: their source and when they were accepted.
    waiting: BTreeMap<ConnectionId, (Source, Millis)>,
    /// Unauthenticated connections without the admission timer (pairing: held until their slot
    /// expires) and their source.
    untimed: BTreeMap<ConnectionId, Source>,
    /// Admitted connections and their source.
    admitted: BTreeMap<ConnectionId, Source>,
    failures: BTreeMap<Source, VecDeque<Millis>>,
    refused_until: BTreeMap<Source, Millis>,
    buckets: BTreeMap<RoomId, Bucket>,
}

impl Limits {
    /// Limits with these numbers.
    #[must_use]
    pub fn new(config: LimitConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    /// A connection from `source` was accepted at `now`: counted as unauthenticated, or refused
    /// (`Rate` for a source over its share or refused after failed proofs, `Busy` when the
    /// relay holds its most unauthenticated connections).
    ///
    /// # Errors
    /// The refusal.
    pub fn open(
        &mut self,
        connection: ConnectionId,
        source: Source,
        now: Millis,
    ) -> Result<(), RefusalReason> {
        if self.refused(source, now) {
            return Err(RefusalReason::Rate);
        }
        let waiting = self.waiting.values().map(|(s, _)| s);
        let from_source = waiting
            .chain(self.untimed.values())
            .filter(|s| **s == source)
            .count();
        if from_source >= self.config.unauthenticated_per_source as usize {
            return Err(RefusalReason::Rate);
        }
        if self.waiting.len() + self.untimed.len() >= self.config.unauthenticated_total as usize {
            return Err(RefusalReason::Busy);
        }
        self.waiting.insert(connection, (source, now));
        Ok(())
    }

    /// The connection was admitted to a room: it no longer counts as unauthenticated.
    pub fn admitted(&mut self, connection: ConnectionId) {
        if let Some((source, _)) = self.waiting.remove(&connection) {
            self.admitted.insert(connection, source);
        }
    }

    /// The connection became a pairing connection: still counted against its source and the
    /// total, without the admission timer (its slot's lifetime bounds it).
    pub fn untimed(&mut self, connection: ConnectionId) {
        if let Some((source, _)) = self.waiting.remove(&connection) {
            self.untimed.insert(connection, source);
        }
    }

    /// The connection closed.
    pub fn closed(&mut self, connection: ConnectionId) {
        self.waiting.remove(&connection);
        self.untimed.remove(&connection);
        self.admitted.remove(&connection);
    }

    /// The connection's proof failed at `now`; after [`LimitConfig::failed_proofs`] within the
    /// window its source is refused for [`LimitConfig::refusal_ms`].
    pub fn failed_proof(&mut self, connection: ConnectionId, now: Millis) {
        let Some(source) = self.source(connection) else {
            return;
        };
        let failures = self.failures.entry(source).or_default();
        failures.push_back(now);
        while failures
            .front()
            .is_some_and(|t| t.plus(self.config.failed_proof_window_ms) <= now)
        {
            failures.pop_front();
        }
        if failures.len() >= self.config.failed_proofs as usize {
            failures.clear();
            self.refused_until
                .insert(source, now.plus(self.config.refusal_ms));
        }
    }

    /// Unauthenticated connections past their time to admission at `now`.
    #[must_use]
    pub fn overdue(&self, now: Millis) -> Vec<ConnectionId> {
        self.waiting
            .iter()
            .filter(|(_, (_, at))| at.plus(self.config.admission_ms) <= now)
            .map(|(c, _)| *c)
            .collect()
    }

    /// Takes one record from the room's bucket at `now`; `false` when it is empty.
    pub fn record(&mut self, room: RoomId, now: Millis) -> bool {
        let burst = u64::from(self.config.record_burst) * 1000;
        let bucket = self.buckets.entry(room).or_insert(Bucket {
            milli_tokens: burst,
            at: now,
        });
        let elapsed = now.0.saturating_sub(bucket.at.0);
        let refill = elapsed.saturating_mul(u64::from(self.config.records_per_second));
        bucket.milli_tokens = bucket.milli_tokens.saturating_add(refill).min(burst);
        bucket.at = now;
        if bucket.milli_tokens < 1000 {
            return false;
        }
        bucket.milli_tokens -= 1000;
        true
    }

    /// Forgets expired refusals and the buckets of rooms that are full again (memory).
    pub fn forget_idle(&mut self, now: Millis) {
        self.refused_until.retain(|_, until| *until > now);
        let window = self.config.failed_proof_window_ms;
        self.failures
            .retain(|_, f| f.back().is_some_and(|t| t.plus(window) > now));
        let config = self.config;
        self.buckets.retain(|_, b| {
            let full = u64::from(config.record_burst) * 1000;
            let refill = now.0.saturating_sub(b.at.0) * u64::from(config.records_per_second);
            b.milli_tokens.saturating_add(refill) < full
        });
    }

    fn source(&self, connection: ConnectionId) -> Option<Source> {
        self.waiting
            .get(&connection)
            .map(|(s, _)| *s)
            .or_else(|| self.untimed.get(&connection).copied())
            .or_else(|| self.admitted.get(&connection).copied())
    }

    fn refused(&self, source: Source, now: Millis) -> bool {
        self.refused_until.get(&source).is_some_and(|t| *t > now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Source = Source([1; 16]);
    const B: Source = Source([2; 16]);
    const T0: Millis = Millis(1_000_000);

    fn conn(n: u64) -> ConnectionId {
        ConnectionId(n)
    }

    /// Criterion 9: the 17th idle connection of one source is refused while another source is
    /// admitted; closing one frees its place.
    #[test]
    fn a_source_holds_at_most_16_unauthenticated_connections() {
        let mut limits = Limits::new(LimitConfig::default());
        for n in 0..16 {
            limits.open(conn(n), A, T0).unwrap();
        }
        assert_eq!(limits.open(conn(16), A, T0), Err(RefusalReason::Rate));
        limits.open(conn(17), B, T0).unwrap();
        limits.closed(conn(3));
        limits.open(conn(18), A, T0).unwrap();
        // An admitted connection does not count against its source.
        limits.admitted(conn(4));
        limits.open(conn(19), A, T0).unwrap();
        // A pairing connection still counts, without the timer (architect review B2).
        limits.untimed(conn(5));
        assert_eq!(limits.open(conn(20), A, T0), Err(RefusalReason::Rate));
        assert!(!limits.overdue(T0.plus(60_000)).contains(&conn(5)));
    }

    #[test]
    fn the_relay_holds_at_most_512_unauthenticated_connections() {
        let mut limits = Limits::new(LimitConfig::default());
        for n in 0..512_u64 {
            let mut source = [0; 16];
            source[..8].copy_from_slice(&n.to_le_bytes());
            limits.open(conn(n), Source(source), T0).unwrap();
        }
        assert_eq!(limits.open(conn(600), B, T0), Err(RefusalReason::Busy));
    }

    /// Criteria 8, 9: an unauthenticated connection is overdue 10 s after its accept.
    #[test]
    fn unauthenticated_connections_are_overdue_after_10_s() {
        let mut limits = Limits::new(LimitConfig::default());
        limits.open(conn(1), A, T0).unwrap();
        limits.open(conn(2), A, T0.plus(5_000)).unwrap();
        limits.open(conn(3), A, T0).unwrap();
        limits.admitted(conn(3));
        assert_eq!(limits.overdue(T0.plus(9_999)), []);
        assert_eq!(limits.overdue(T0.plus(10_000)), vec![conn(1)]);
    }

    /// Criterion 9: 30 failed proofs within a minute refuse that source for 60 s, and only it.
    #[test]
    fn thirty_failed_proofs_refuse_the_source_for_60_s() {
        let mut limits = Limits::new(LimitConfig::default());
        for n in 0..30 {
            limits.open(conn(n), A, T0).unwrap();
            limits.failed_proof(conn(n), T0.plus(n * 100));
            limits.closed(conn(n));
        }
        let after = T0.plus(3_000);
        assert_eq!(limits.open(conn(100), A, after), Err(RefusalReason::Rate));
        limits.open(conn(101), B, after).unwrap();
        // The 30th failure came at 2.9 s: refused until 62.9 s.
        let until = T0.plus(2_900 + 60_000);
        assert_eq!(
            limits.open(conn(102), A, Millis(until.0 - 1)),
            Err(RefusalReason::Rate)
        );
        limits.open(conn(103), A, until).unwrap();
    }

    /// Failures spread over more than a minute do not add up.
    #[test]
    fn failures_older_than_a_minute_are_forgotten() {
        let mut limits = Limits::new(LimitConfig::default());
        limits.open(conn(1), A, T0).unwrap();
        for n in 0..60 {
            limits.failed_proof(conn(1), T0.plus(n * 3_000));
        }
        limits.open(conn(2), A, T0.plus(181_000)).unwrap();
    }

    /// Criterion 10: 100 records per second with bursts of 1,000 per room.
    #[test]
    fn the_record_bucket_allows_bursts_of_1000_then_100_per_second() {
        let mut limits = Limits::new(LimitConfig::default());
        let room = RoomId([7; 16]);
        let other = RoomId([8; 16]);
        for _ in 0..1_000 {
            assert!(limits.record(room, T0));
        }
        assert!(!limits.record(room, T0));
        assert!(limits.record(other, T0), "another room is unaffected");
        assert!(!limits.record(room, T0.plus(9)));
        assert!(limits.record(room, T0.plus(10)));
        let mut allowed = 0;
        for ms in 11..=1_010 {
            while limits.record(room, T0.plus(ms)) {
                allowed += 1;
            }
        }
        assert_eq!(allowed, 100);
    }

    /// The numbers are settings.
    #[test]
    fn the_numbers_are_configurable() {
        let config = LimitConfig {
            unauthenticated_per_source: 1,
            record_burst: 1,
            ..LimitConfig::default()
        };
        let mut limits = Limits::new(config);
        limits.open(conn(1), A, T0).unwrap();
        assert_eq!(limits.open(conn(2), A, T0), Err(RefusalReason::Rate));
        assert!(limits.record(RoomId([1; 16]), T0));
        assert!(!limits.record(RoomId([1; 16]), T0));
    }
}
