//! Whether an account's quota leaves room for a Start over (criterion 32d point 6, Proposal).

use crate::settings::Bytes;

/// What a Start over needs left of the account's quota: room for the new group's keyring,
/// devices list and first snapshot (1 MiB, Proposal of the architect's b4b pass 3.1).
pub const START_OVER_HEADROOM: Bytes = Bytes(1024 * 1024);

/// Whether Start over is refused `full`: the account has a quota and the quota less everything
/// its links store (old ones included) is below [`START_OVER_HEADROOM`].
#[must_use]
pub fn start_over_full(quota: Option<Bytes>, stored: Bytes) -> bool {
    quota.is_some_and(|quota| quota.0.saturating_sub(stored.0) < START_OVER_HEADROOM.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_quota_with_less_than_one_mebibyte_left_refuses() {
        const MIB: u64 = 1024 * 1024;
        assert!(!start_over_full(None, Bytes(u64::MAX)));
        assert!(!start_over_full(Some(Bytes(10 * MIB)), Bytes(9 * MIB)));
        assert!(start_over_full(Some(Bytes(10 * MIB)), Bytes(9 * MIB + 1)));
        assert!(start_over_full(Some(Bytes(10 * MIB)), Bytes(11 * MIB)));
        assert!(start_over_full(Some(Bytes(MIB - 1)), Bytes(0)));
    }
}
