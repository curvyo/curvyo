//! Connector hooks (ADR gy9m option A, R2 to R4, R7, R9): the folders hooks are read from and the
//! ownership rule, the call of one hook with a cleared environment and a time limit, the runner
//! thread, the shipped `pwm-sysfs` hook's logic and the audit line of each configured hook.

mod folders;
pub mod inputs;
pub mod jog_input;
pub mod pwm_sysfs;
mod runner;
mod spawn;
mod verdict;

use std::time::Duration;

pub use folders::{DEFAULT_FOLDERS, HookFolders, HooksDirError};
pub use runner::{Reply, Request, Runner};
pub use spawn::{MAX_OUTPUT, Outcome, call, command, kill_group};
pub use verdict::{FileFacts, FileKind, Unusable, verdict};

/// How long a hook call may run before it is killed and counts as failed (ADR gy9m decision 3):
/// one constant, no option; tests pass their own limit to [`Runner::new`].
pub const HOOK_TIMEOUT: Duration = Duration::from_secs(5);

/// The SHA-256 of the file at `path` as lowercase hex, read in pieces (R7).
///
/// # Errors
/// The file cannot be read.
pub fn sha256_hex(path: &std::path::Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 8192];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    let mut hex = String::with_capacity(64);
    for byte in hasher.finalize() {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}
