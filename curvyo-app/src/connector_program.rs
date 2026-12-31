//! The connector program beside the app: found, started in a process group of its own, and how it
//! ended (`specs/0169`, ADR 0107 decision 2).

use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use curvyo_connector_core::{Failure, exit_text, sidecar_args};

/// The connector program's name before the platform's suffix.
const PROGRAM: &str = "curvyo-connector-server";
/// The file the program's output goes to, emptied at each start.
pub(crate) const OUTPUT_LOG: &str = "output.log";

/// How a process ended, in the core's words: its code, or the signal that killed it (unix).
pub(crate) fn exit_of(status: std::process::ExitStatus) -> Option<String> {
    #[cfg(unix)]
    let signal = std::os::unix::process::ExitStatusExt::signal(&status);
    #[cfg(not(unix))]
    let signal = None;
    exit_text(status.code(), signal)
}

/// `PROGRAM` in `dir`, or why it cannot be run.
pub(crate) fn find_program(dir: &Path) -> Result<PathBuf, Failure> {
    let path = dir.join(format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX));
    match std::fs::metadata(&path) {
        Ok(meta) if meta.is_file() => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                if meta.permissions().mode() & 0o111 == 0 {
                    return Err(Failure::NoPermission {
                        path: path.display().to_string(),
                    });
                }
            }
            Ok(path)
        }
        Err(e) if e.kind() == ErrorKind::PermissionDenied => Err(Failure::NoPermission {
            path: path.display().to_string(),
        }),
        Ok(_) | Err(_) => Err(not_found(dir)),
    }
}

fn not_found(dir: &Path) -> Failure {
    Failure::NotFound {
        folder: dir.display().to_string(),
    }
}

/// Starts `program` on `state_dir` with exactly `--state-dir <dir>`: no stdin, its output in
/// `output.log` (emptied now), in a process group of its own so the app's terminal signals and
/// its end do not reach it (ADR 0107 decision 2).
pub(crate) fn spawn(program: &Path, state_dir: &Path) -> Result<Child, Failure> {
    let log = |cause: std::io::Error| Failure::WriteFailed {
        cause: format!("{OUTPUT_LOG}: {cause}"),
    };
    let out = File::create(state_dir.join(OUTPUT_LOG)).map_err(log)?;
    let err = out.try_clone().map_err(log)?;
    let mut command = Command::new(program);
    command
        .args(sidecar_args(state_dir))
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    detach(&mut command, true);
    let started = command.spawn().or_else(|first| {
        // A job object of the app's own may refuse the breakaway: try again without it.
        if cfg!(windows) && first.kind() == ErrorKind::PermissionDenied {
            detach(&mut command, false);
            command.spawn()
        } else {
            Err(first)
        }
    });
    started.map_err(|e| match e.kind() {
        ErrorKind::PermissionDenied => Failure::NoPermission {
            path: program.display().to_string(),
        },
        ErrorKind::NotFound => program.parent().map_or_else(
            || Failure::Other {
                text: e.to_string(),
            },
            not_found,
        ),
        _ => Failure::Other {
            text: e.to_string(),
        },
    })
}

#[cfg(unix)]
fn detach(command: &mut Command, _breakaway: bool) {
    use std::os::unix::process::CommandExt as _;
    command.process_group(0);
}

#[cfg(windows)]
fn detach(command: &mut Command, breakaway: bool) {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let mut flags = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP;
    if breakaway {
        flags |= CREATE_BREAKAWAY_FROM_JOB;
    }
    command.creation_flags(flags);
}
