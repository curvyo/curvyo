//! The server's clock: the one place sign-in reads the time of day.

use std::time::{SystemTime, UNIX_EPOCH};

use curvyo_account_core::UnixTime;

/// Now, in whole seconds since the Unix epoch (0 for a clock before it).
pub(crate) fn now() -> UnixTime {
    UnixTime(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    )
}
