//! The connection table of the LAN listener (`specs/yccg-cloud` criterion 78, ADR m3wr decision
//! 6, `adrs.md` §d.2.8): who may hold a connection, before and after authentication. Pure, time
//! passed in.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// Unauthenticated connections one address may hold at once.
pub const UNAUTHENTICATED_PER_ADDRESS: usize = 2;
/// Unauthenticated connections held at once in total.
pub const UNAUTHENTICATED_TOTAL: usize = 16;
/// How long a connection may stay unauthenticated after accept, the TLS handshake included.
pub const UNAUTHENTICATED_MS: u64 = 10_000;
/// Authenticated connections at once; the last one is kept for an owner.
pub const MAX_CONNECTIONS: usize = 32;

/// One accepted connection's place in the table.
pub type SlotId = u64;

/// What the table says to a connection that authenticated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    /// It holds an authenticated place now.
    Admitted,
    /// Every place an owner does not need is taken: `Error{Busy}` and close.
    Busy,
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    address: IpAddr,
    accepted: Instant,
    authenticated: bool,
}

/// The table: every open connection by its id.
#[derive(Debug, Default)]
pub struct Slots {
    next: SlotId,
    open: BTreeMap<SlotId, Entry>,
}

impl Slots {
    /// An empty table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn unauthenticated(&self) -> impl Iterator<Item = &Entry> {
        self.open.values().filter(|e| !e.authenticated)
    }

    /// A connection from `address` was accepted at `now`: its place, or `None` when the address or
    /// the table holds its limit of unauthenticated connections (it is closed before any byte).
    /// Connections past their deadline are dropped from the count first.
    pub fn accept(&mut self, address: IpAddr, now: Instant) -> Option<SlotId> {
        self.expire(now);
        let from_here = self
            .unauthenticated()
            .filter(|e| e.address == address)
            .count();
        if from_here >= UNAUTHENTICATED_PER_ADDRESS
            || self.unauthenticated().count() >= UNAUTHENTICATED_TOTAL
        {
            return None;
        }
        self.next += 1;
        self.open.insert(
            self.next,
            Entry {
                address,
                accepted: now,
                authenticated: false,
            },
        );
        Some(self.next)
    }

    /// The moment the unauthenticated connection `id` is cut, if it still is unauthenticated.
    #[must_use]
    pub fn deadline(&self, id: SlotId) -> Option<Instant> {
        self.open
            .get(&id)
            .filter(|e| !e.authenticated)
            .map(|e| e.accepted + Duration::from_millis(UNAUTHENTICATED_MS))
    }

    /// The connection `id` authenticated as an owner or not: it moves to an authenticated place,
    /// unless the places are full (the last one only for an owner). An open connection is never
    /// closed for a newcomer (J7).
    pub fn authenticate(&mut self, id: SlotId, owner: bool) -> Admission {
        let held = self.open.values().filter(|e| e.authenticated).count();
        let Some(entry) = self.open.get_mut(&id) else {
            return Admission::Busy;
        };
        if entry.authenticated {
            return Admission::Admitted;
        }
        let limit = if owner {
            MAX_CONNECTIONS
        } else {
            MAX_CONNECTIONS - 1
        };
        if held >= limit {
            return Admission::Busy;
        }
        entry.authenticated = true;
        Admission::Admitted
    }

    /// The connection `id` closed.
    pub fn release(&mut self, id: SlotId) {
        self.open.remove(&id);
    }

    /// Drops the unauthenticated connections whose deadline passed (their threads close them on
    /// their own; the table no longer counts them).
    fn expire(&mut self, now: Instant) {
        let limit = Duration::from_millis(UNAUTHENTICATED_MS);
        self.open
            .retain(|_, e| e.authenticated || now.saturating_duration_since(e.accepted) < limit);
    }

    /// Unauthenticated and authenticated connections counted now.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        let unauthenticated = self.unauthenticated().count();
        (unauthenticated, self.open.len() - unauthenticated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(last: u8) -> IpAddr {
        IpAddr::from([192, 168, 1, last])
    }

    #[test]
    fn one_address_holds_two_and_the_table_sixteen_unauthenticated() {
        let now = Instant::now();
        let mut slots = Slots::new();
        assert!(slots.accept(ip(1), now).is_some());
        assert!(slots.accept(ip(1), now).is_some());
        assert_eq!(slots.accept(ip(1), now), None);
        for last in 2..=15 {
            assert!(slots.accept(ip(last), now).is_some());
        }
        assert_eq!(slots.counts(), (16, 0));
        assert_eq!(slots.accept(ip(99), now), None);
        // Ten seconds on, the idle ones no longer count.
        let later = now + Duration::from_millis(UNAUTHENTICATED_MS);
        assert!(slots.accept(ip(1), later).is_some());
    }

    #[test]
    fn an_authenticated_connection_leaves_the_unauthenticated_count_and_its_deadline() {
        let now = Instant::now();
        let mut slots = Slots::new();
        let a = slots.accept(ip(1), now).unwrap();
        let b = slots.accept(ip(1), now).unwrap();
        assert_eq!(
            slots.deadline(a),
            Some(now + Duration::from_millis(UNAUTHENTICATED_MS))
        );
        assert_eq!(slots.authenticate(a, false), Admission::Admitted);
        assert_eq!(slots.deadline(a), None);
        assert!(slots.accept(ip(1), now).is_some());
        slots.release(b);
        assert_eq!(slots.counts(), (1, 1));
    }

    #[test]
    fn c46_the_last_of_32_places_is_kept_for_an_owner_and_nothing_open_is_closed() {
        let now = Instant::now();
        let mut slots = Slots::new();
        assert_eq!(MAX_CONNECTIONS, 32);
        for last in 1..32 {
            let id = slots.accept(ip(last), now).unwrap();
            assert_eq!(slots.authenticate(id, false), Admission::Admitted);
        }
        let member = slots.accept(ip(40), now).unwrap();
        assert_eq!(slots.authenticate(member, false), Admission::Busy);
        let owner = slots.accept(ip(41), now).unwrap();
        assert_eq!(slots.authenticate(owner, true), Admission::Admitted);
        let late_owner = slots.accept(ip(42), now).unwrap();
        assert_eq!(slots.authenticate(late_owner, true), Admission::Busy);
        assert_eq!(slots.counts(), (2, 32));
    }
}
