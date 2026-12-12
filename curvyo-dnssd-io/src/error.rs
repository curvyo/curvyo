//! The fixed reasons a DNS-SD search cannot run, in the words a caller shows its user.

/// Why a search cannot run: the fixed words the caller shows after "Not available on this computer:".
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BrowseError {
    /// The system bus cannot be reached.
    #[error("no system bus")]
    NoSystemBus,
    /// No `org.freedesktop.Avahi` name owner; the daemon is never started for a search.
    #[error("Avahi is not running")]
    AvahiNotRunning,
    /// The name owner dropped while the search was open.
    #[error("Avahi stopped during the search")]
    AvahiStopped,
    /// Any other D-Bus error on the search.
    #[error("Avahi could not start the search")]
    SearchFailed,
}
