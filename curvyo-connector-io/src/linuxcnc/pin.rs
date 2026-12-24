//! The one HAL pin Curvyo reads: `iocontrol.0.tool-change`, TRUE while an `M6` waits for the changer
//! (`specs/bkdk` S1-C31, ADR 3vpj decision 9). `halcmd getp` runs as its own process on the host,
//! read-only: no `setp`, no linked `LinuxCNC` code. It runs on the link's thread, outside the hub's lock.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The pin that is TRUE while a tool change waits.
pub const TOOL_CHANGE: &str = "iocontrol.0.tool-change";
/// How long a `halcmd` call may take before it is killed: short, because it runs on the link's
/// thread and a Stop waits behind it.
pub const TIMEOUT: Duration = Duration::from_millis(100);
/// How often the pin is read while a job runs.
pub const EVERY: Duration = Duration::from_millis(300);

/// `halcmd getp <pin>` run by `program`: `Some(value)` when it answered `TRUE` or `FALSE`; `None`
/// when it is not found, fails, answers anything else or takes longer than `timeout`.
#[must_use]
pub fn read(program: &str, pin: &str, timeout: Duration) -> Option<bool> {
    let mut child = Command::new(program)
        .args(["getp", pin])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < timeout => {
                std::thread::sleep(Duration::from_millis(5));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    if !status.success() {
        return None;
    }
    match text.trim().to_ascii_uppercase().as_str() {
        "TRUE" | "1" => Some(true),
        "FALSE" | "0" => Some(false),
        _ => None,
    }
}
