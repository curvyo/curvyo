//! The limits on sign-in starts and callback failures per client source (ADR k68q note
//! 2026-12-14 decision 9), in memory.

use std::collections::{BTreeMap, VecDeque};

use crate::ids::Source;
use crate::time::{Seconds, UnixTime};

/// At most this many starts in [`STARTS_WINDOW`] per source.
pub const STARTS_MAX: usize = 30;
/// The sliding window of starts.
pub const STARTS_WINDOW: Seconds = Seconds(60);
/// The window in which callback failures are counted.
pub const CALLBACK_WINDOW: Seconds = Seconds(60);
/// The failure that fills the window to this many blocks the source.
pub const CALLBACK_FREE: usize = 50;
/// The longest block.
pub const BLOCK_MAX: Seconds = Seconds(900);
/// After this long without a failure the strikes are forgotten (twice the longest block, so the
/// longest block repeats).
pub const CALLBACK_QUIET: Seconds = Seconds(1_800);
/// The most sources held per table; the least recent is dropped for a new one.
pub const SOURCES_MAX: usize = 65_536;

/// The answer to a start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// Go ahead (the start is counted).
    Allowed,
    /// Too many: wait this long; `first` is true for the first refusal since the last start that
    /// was allowed, which is the one that is audited.
    Wait {
        /// How long to wait.
        wait: Seconds,
        /// Whether this is the first refusal of this block.
        first: bool,
    },
}

/// The answer to a callback before it is looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Look at it.
    Open,
    /// Refuse it as throttled; `first` is true for the first refusal of this block, which is the
    /// one that is audited.
    Blocked {
        /// How long to wait.
        wait: Seconds,
        /// Whether this is the first refusal of the block.
        first: bool,
    },
}

#[derive(Debug, Default)]
struct Failures {
    window: VecDeque<UnixTime>,
    strikes: u32,
    blocked_until: Option<UnixTime>,
    announced: bool,
    last_failure: Option<UnixTime>,
    last_seen: u64,
}

#[derive(Debug, Default)]
struct Starts {
    times: VecDeque<UnixTime>,
    seen: u64,
    announced: bool,
}

/// The starts and callback failures of the sources seen.
#[derive(Debug, Default)]
pub struct Throttle {
    starts: BTreeMap<Source, Starts>,
    failures: BTreeMap<Source, Failures>,
}

/// Makes room for a new key by dropping the entry with the oldest `seen`.
fn make_room<V>(map: &mut BTreeMap<Source, V>, seen: impl Fn(&V) -> u64) {
    if map.len() >= SOURCES_MAX
        && let Some(oldest) = map.iter().min_by_key(|(_, v)| seen(v)).map(|(k, _)| *k)
    {
        map.remove(&oldest);
    }
}

impl Throttle {
    /// Counts a start of `source` at `now`, or says how long to wait.
    pub fn start(&mut self, source: Source, now: UnixTime) -> Start {
        if !self.starts.contains_key(&source) {
            make_room(&mut self.starts, |s| s.seen);
        }
        let state = self.starts.entry(source).or_default();
        state.seen = now.0;
        let times = &mut state.times;
        while times
            .front()
            .is_some_and(|t| now.since(*t) >= STARTS_WINDOW)
        {
            times.pop_front();
        }
        if times.len() >= STARTS_MAX {
            let oldest = times.front().copied().unwrap_or(now);
            let wait = oldest.plus(STARTS_WINDOW).since(now);
            let first = !state.announced;
            state.announced = true;
            return Start::Wait {
                wait: Seconds(wait.0.max(1)),
                first,
            };
        }
        times.push_back(now);
        state.announced = false;
        Start::Allowed
    }

    /// Whether a callback of `source` may be looked at at `now`.
    pub fn gate(&mut self, source: Source, now: UnixTime) -> Gate {
        let Some(state) = self.failures.get_mut(&source) else {
            return Gate::Open;
        };
        state.last_seen = now.0;
        match state.blocked_until {
            Some(until) if now < until => {
                let first = !state.announced;
                state.announced = true;
                Gate::Blocked {
                    wait: Seconds(until.since(now).0.max(1)),
                    first,
                }
            }
            _ => Gate::Open,
        }
    }

    /// Counts a failed callback of `source` at `now`: it joins the window; the 50th in the
    /// window, and every failure after an earlier strike, blocks the source for
    /// `min(2^strikes, 900)` seconds.
    pub fn failed(&mut self, source: Source, now: UnixTime) {
        if !self.failures.contains_key(&source) {
            make_room(&mut self.failures, |f| f.last_seen);
        }
        let state = self.failures.entry(source).or_default();
        state.last_seen = now.0;
        if state
            .last_failure
            .is_some_and(|last| now.since(last) >= CALLBACK_QUIET)
        {
            state.strikes = 0;
        }
        state.last_failure = Some(now);
        while state
            .window
            .front()
            .is_some_and(|t| now.since(*t) >= CALLBACK_WINDOW)
        {
            state.window.pop_front();
        }
        if state.strikes == 0 && state.window.len() < CALLBACK_FREE {
            state.window.push_back(now);
        }
        if state.strikes > 0 || state.window.len() >= CALLBACK_FREE {
            state.strikes = state.strikes.saturating_add(1);
            let block = 2_u64
                .checked_pow(state.strikes)
                .map_or(BLOCK_MAX.0, |s| s.min(BLOCK_MAX.0));
            state.blocked_until = Some(now.plus(Seconds(block)));
            state.announced = false;
        }
    }
}
