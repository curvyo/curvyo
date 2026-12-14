//! The byte quotas of rooms and the instance as pure rules over numbers passed in (ADR 17n3
//! decision 6, criterion 11), with the record of what each connection was last told.

use crate::time::Millis;

/// A number of stored bytes: the keyring entries, live record envelopes and current snapshot
/// parts of a room (not the files' framing, not staged parts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bytes(pub u64);

/// The default room quota: 2 GB in decimal units (ADR k68q note 2026-12-13, ux-notes 7.1).
pub const ROOM_QUOTA_DEFAULT: Bytes = Bytes(2_000_000_000);

/// The shortest time between two `Usage` frames on one connection (ADR 17n3 decision 2).
pub const USAGE_INTERVAL_MS: u64 = 60_000;

/// What the instance admin allows: the most one room stores, and the most all rooms store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quotas {
    /// The room quota, always set.
    pub room: Bytes,
    /// The instance total; `None` is unset.
    pub total: Option<Bytes>,
}

impl Default for Quotas {
    fn default() -> Self {
        Self {
            room: ROOM_QUOTA_DEFAULT,
            total: None,
        }
    }
}

impl Quotas {
    /// The most one room may hold when the other rooms hold `others` bytes.
    pub(super) fn allowance(&self, others: u64) -> Allowance {
        let under_total = self
            .total
            .map_or(u64::MAX, |total| total.0.saturating_sub(others));
        Allowance {
            max: self.room.0.min(under_total),
        }
    }
}

/// The room's room for more bytes at one moment: its quota, cut by what the total leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Allowance {
    max: u64,
}

impl Allowance {
    /// The allowance cut to `cap` bytes (an owner's quota less its other rooms).
    pub(super) fn capped(self, cap: u64) -> Self {
        Self {
            max: self.max.min(cap),
        }
    }

    /// Whether a room holding `used` bytes may store `len` more.
    pub(super) fn admits_push(self, used: u64, len: u64) -> bool {
        used.saturating_add(len) <= self.max
    }

    /// Whether a snapshot is admitted: the room, `after` its swap and prune, is within the
    /// allowance or no larger than `before`, so a full room can always compact. Lowering a quota
    /// below a room's use deletes nothing; it only stops growth.
    pub(super) fn admits_snapshot(self, before: u64, after: u64) -> bool {
        after <= self.max || after <= before
    }
}

/// What a connection was last told: the numbers and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct UsageSent {
    pub(super) used: u64,
    pub(super) quota: u64,
    pub(super) at: Millis,
}

impl UsageSent {
    /// Whether `used` and `quota` now differ from what was sent and the interval has passed.
    pub(super) fn due(&self, used: u64, quota: u64, now: Millis) -> bool {
        (self.used, self.quota) != (used, quota) && self.at.plus(USAGE_INTERVAL_MS) <= now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;

    #[test]
    fn the_default_room_quota_is_two_decimal_gigabytes_and_no_total() {
        assert_eq!(Quotas::default().room, Bytes(2 * GB));
        assert_eq!(Quotas::default().total, None);
    }

    #[test]
    fn a_push_fits_up_to_the_quota_exactly() {
        let a = Quotas::default().allowance(0);
        assert!(a.admits_push(2 * GB - 10, 10));
        assert!(!a.admits_push(2 * GB - 10, 11));
        assert!(!a.admits_push(u64::MAX, 1));
    }

    #[test]
    fn the_total_cuts_the_room_quota_by_what_the_others_hold() {
        let quotas = Quotas {
            room: Bytes(100),
            total: Some(Bytes(150)),
        };
        assert!(quotas.allowance(0).admits_push(0, 100));
        assert!(quotas.allowance(100).admits_push(0, 50));
        assert!(!quotas.allowance(100).admits_push(0, 51));
        assert!(
            !quotas.allowance(200).admits_push(0, 1),
            "the total is gone"
        );
    }

    #[test]
    fn a_snapshot_is_admitted_within_the_allowance_or_when_no_larger() {
        let a = Quotas {
            room: Bytes(100),
            total: None,
        }
        .allowance(0);
        assert!(a.admits_snapshot(90, 100));
        assert!(!a.admits_snapshot(90, 101));
        assert!(a.admits_snapshot(150, 150), "over the quota but no larger");
        assert!(a.admits_snapshot(150, 120));
        assert!(!a.admits_snapshot(150, 151));
    }

    #[test]
    fn a_usage_is_due_only_on_change_and_after_the_interval() {
        let sent = UsageSent {
            used: 5,
            quota: 9,
            at: Millis(1_000),
        };
        let later = Millis(1_000 + USAGE_INTERVAL_MS);
        assert!(!sent.due(5, 9, later), "nothing changed");
        assert!(!sent.due(6, 9, Millis(later.0 - 1)), "too soon");
        assert!(sent.due(6, 9, later));
        assert!(sent.due(5, 10, later), "a raised quota is a change");
    }
}
