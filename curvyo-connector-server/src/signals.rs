//! SIGINT and SIGTERM as events for the main thread (`specs/0064-machine-connector/adrs.md` C11,
//! `specs/yccg-cloud` criterion 124): every signal is forwarded, so a first one lets a running
//! job finish and a second one stops it.
//!
//! A handler is installed process-wide, so whichever thread the kernel picks, the signal only
//! reaches the main thread's `wait`. Blocking the signals and `sigwait` is not enough: `serialport`
//! waits in `ppoll` with an empty mask, which unblocks them in the serial thread, and the default
//! action then killed the process without the safe stop of G16.

use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

/// Installs the handlers; call it before any thread starts.
///
/// # Errors
/// The operating system's refusal.
pub fn install() -> std::io::Result<Signals> {
    Signals::new([SIGINT, SIGTERM])
}

/// Calls `each` for every SIGINT or SIGTERM until it returns false.
pub fn forward(signals: &mut Signals, mut each: impl FnMut() -> bool) {
    for _ in signals.forever() {
        if !each() {
            return;
        }
    }
}
