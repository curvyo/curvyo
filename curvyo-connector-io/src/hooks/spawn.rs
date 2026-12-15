//! One call of a hook (ADR gy9m R3; criteria 48, 51): no shell, no arguments, a cleared
//! environment, working directory `/`, stdin null, the output read on its own threads and cut to
//! 4 KiB, killed at the limit.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use curvyo_connector_core::addon::HookCause;

/// The most bytes of a hook's output kept for the journal.
pub const MAX_OUTPUT: usize = 4096;

/// How often a running hook is looked at.
const POLL: Duration = Duration::from_millis(10);

/// What a call gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// `Ok` for exit 0, else why it failed.
    pub result: Result<(), HookCause>,
    /// The first 4 KiB of stdout and stderr, for the journal (empty after a kill).
    pub output: String,
}

/// Reads `pipe` to its end and keeps the first [`MAX_OUTPUT`] bytes.
fn drain(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buffer = [0_u8; 4096];
        while let Ok(n) = pipe.read(&mut buffer) {
            if n == 0 {
                break;
            }
            let room = MAX_OUTPUT.saturating_sub(kept.len());
            kept.extend_from_slice(&buffer[..n.min(room)]);
        }
        kept
    })
}

/// The command for the hook at `path` with exactly `env`.
#[must_use]
pub fn command(path: &Path, env: &[(&'static str, String)]) -> Command {
    let mut command = Command::new(path);
    command
        .env_clear()
        .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command
}

/// Kills the child and everything it started (its process group: [`command`] makes the child
/// its leader), then reaps it, so nothing is left running. `kill` is the shell's own, no
/// `unsafe` and no extra crate; the spelling is the POSIX one, because `dash` (the `/bin/sh` of
/// Debian and Raspberry Pi OS) takes `--` only after `-s`.
pub fn kill_group(child: &mut Child) {
    #[cfg(unix)]
    {
        let group = format!("kill -s KILL -- -{}", child.id());
        let _ = Command::new("/bin/sh")
            .args(["-c", &group])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Runs the hook at `path` with `env`, killed after `limit`.
#[must_use]
pub fn call(path: &Path, env: &[(&'static str, String)], limit: Duration) -> Outcome {
    let failed = |cause| Outcome {
        result: Err(cause),
        output: String::new(),
    };
    let Ok(mut child) = command(path, env).spawn() else {
        return failed(HookCause::Exit(None));
    };
    let readers = (
        child.stdout.take().map(drain),
        child.stderr.take().map(drain),
    );
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut output = Vec::new();
                for reader in [readers.0, readers.1].into_iter().flatten() {
                    output.extend(reader.join().unwrap_or_default());
                }
                output.truncate(MAX_OUTPUT);
                return Outcome {
                    result: if status.success() {
                        Ok(())
                    } else {
                        Err(HookCause::Exit(status.code()))
                    },
                    output: String::from_utf8_lossy(&output).into_owned(),
                };
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            _ => {
                // The readers are not joined: a process the hook left behind may hold the pipes.
                kill_group(&mut child);
                return failed(HookCause::TimedOut);
            }
        }
    }
}
