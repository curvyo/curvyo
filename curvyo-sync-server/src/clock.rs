//! The server's clock: the one place the time of day is read.

use std::time::{SystemTime, UNIX_EPOCH};

use curvyo_account_core::UnixTime;
use curvyo_sync_core::Millis;

/// Now, in whole seconds since the Unix epoch (0 for a clock before it).
pub(crate) fn now() -> UnixTime {
    UnixTime(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    )
}

/// Now, in milliseconds since the Unix epoch, as the relay reads it (invite expiry, pairing
/// slots).
pub(crate) fn millis() -> Millis {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Millis(u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}
