//! Starts, finds and stops the connector program on this computer (`specs/0169`, ADR 0107),
//! with the folders, the clock and the launcher passed in so nothing here needs a window.

use std::fs::File;
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    Child as ChildState, ConnectorConfig, ErrorCode, FIXED_REASON, Failure, LocalSettings,
    LocalStatus, Message, Observed, Probe, SET_WITH_CTL, StartStep, decide, decide_start,
    edits_controller, exit_text, file_name_for, identity_change, local_address, sidecar_args,
};
use curvyo_connector_io::client::{ClientError, connect_on};
use curvyo_connector_io::config_file::{self, ConfigFileError};
use curvyo_connector_io::local_setup::{self, LocalSetupError};
use curvyo_connector_io::log_tail;
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::record::PairingRecord;

use crate::connector_token::{Keep, keep_renewed};
use curvyo_connector_io::state_dir::{self, StateDirError};

use crate::connector_link::effective_role;

/// The connector program's name before the platform's suffix.
const PROGRAM: &str = "curvyo-connector-server";
/// The file the program's output goes to, emptied at each start.
pub(crate) const OUTPUT_LOG: &str = "output.log";
/// The longest one probe of the listen port may take.
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
/// The pause between two looks at a connector that starts or stops.
const POLL: Duration = Duration::from_millis(50);

/// What this session knows of the process it started.
#[derive(Default)]
pub(crate) struct LocalProcess(Mutex<Held>);

#[derive(Default)]
struct Held {
    child: Option<Child>,
    exited: bool,
    /// How the process ended, once it did.
    exit: Option<String>,
    starting: bool,
}

impl LocalProcess {
    fn with<R>(&self, f: impl FnOnce(&mut Held) -> R) -> R {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Looks whether the process ended (which also reaps it): its state and the start flag.
    fn state(&self) -> (ChildState, bool, Option<String>) {
        self.with(|held| {
            if let Some(child) = &mut held.child
                && let Ok(Some(status)) = child.try_wait()
            {
                held.exited = true;
                held.exit = exit_of(status);
            }
            let child = if held.exited {
                ChildState::Exited
            } else if held.child.is_some() {
                ChildState::Running
            } else {
                ChildState::None
            };
            (child, held.starting, held.exit.clone())
        })
    }

    fn begin(&self, child: Option<Child>) {
        self.with(|held| {
            *held = Held {
                child,
                exited: false,
                exit: None,
                starting: true,
            };
        });
    }

    fn settle(&self) {
        self.with(|held| held.starting = false);
    }

    /// The program ended on this app's Stop: nothing to report afterwards.
    fn forget(&self) {
        self.with(|held| *held = Held::default());
    }
}

/// How a process ended, in the core's words: its code, or the signal that killed it (unix).
pub(crate) fn exit_of(status: std::process::ExitStatus) -> Option<String> {
    #[cfg(unix)]
    let signal = std::os::unix::process::ExitStatusExt::signal(&status);
    #[cfg(not(unix))]
    let signal = None;
    exit_text(status.code(), signal)
}

/// Where the program is, how long the app waits and how it keeps the owner's record.
pub(crate) struct Deps<'a> {
    /// The connector's state directory.
    pub(crate) state_dir: &'a Path,
    /// How long a start waits for an answer and a stop for the end.
    pub(crate) wait: Duration,
    /// This computer's name, the owner's name in `clients.json`.
    pub(crate) client_name: &'a str,
    /// Whether a pairing can be kept at all, asked before a fresh directory gets its owner.
    pub(crate) store_ready: &'a dyn Fn() -> Result<(), String>,
    /// Keeps the owner's pairing record.
    pub(crate) save_record: &'a dyn Fn(&PairingRecord) -> Result<(), String>,
    /// Starts the program on the state directory; `None` when no child is kept.
    pub(crate) launch: &'a dyn Fn(&Path) -> Result<Option<Child>, Failure>,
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

/// Whether `port` cannot be bound now on the interface the connector would take.
pub(crate) fn port_in_use(port: u16, reachable: bool) -> bool {
    let ip = if reachable {
        [0, 0, 0, 0]
    } else {
        [127, 0, 0, 1]
    };
    TcpListener::bind(SocketAddr::from((ip, port))).is_err()
}

/// The last line of the program's output, if it printed any.
pub(crate) fn last_line(dir: &Path) -> Option<String> {
    log_tail::last_lines(&dir.join(OUTPUT_LOG), 1)
        .ok()?
        .pop()
        .filter(|line| !line.trim().is_empty())
}

/// What the pinned `Hello` on `port` finds, and whether `record` makes this app its owner.
pub(crate) fn probe(
    dir: &Path,
    port: u16,
    record: Option<&PairingRecord>,
    keep: Keep<'_>,
) -> Probe {
    let Ok(spki) = state_dir::fingerprint(dir) else {
        return Probe::Silent;
    };
    let address = SocketAddr::from(([127, 0, 0, 1], port)).to_string();
    match connect_on(&address, port, PinMode::Expect(spki), PROBE_TIMEOUT) {
        Ok(mut connection) => {
            let owner = record.filter(|r| r.spki == spki).is_some_and(|r| {
                let authenticated = connection
                    .auth(&r.token, std::time::Instant::now() + PROBE_TIMEOUT)
                    .is_ok();
                keep_renewed(r, &mut connection, keep);
                authenticated
                    && effective_role(
                        connection.greeting.mode.as_ref(),
                        connection.session.as_ref().map(|(_, role)| *role),
                    ) == Some(curvyo_connector_core::Role::Owner)
            });
            Probe::Ours { owner }
        }
        Err(ClientError::Unreachable(_) | ClientError::TimedOut | ClientError::BadAddress(_)) => {
            Probe::Silent
        }
        Err(_) => Probe::Other,
    }
}

/// How the connector in `dir` stands now.
pub(crate) fn status(
    dir: &Path,
    process: &LocalProcess,
    record: Option<&PairingRecord>,
    keep: Keep<'_>,
) -> LocalStatus {
    let loaded = config_file::load(dir);
    let config = loaded.as_ref().ok().and_then(Option::as_ref);
    let port = local_address(config).port();
    let (child, starting, exit) = process.state();
    let status = decide(&Observed {
        port,
        has_file: config.is_some(),
        probe: probe(dir, port, record, keep),
        child,
        starting,
        last_line: last_line(dir),
        exit,
    });
    match (status, loaded) {
        (LocalStatus::NotSetUp | LocalStatus::NotRunning, Err(e)) => LocalStatus::NotStarted {
            cause: file_failure(&e),
        },
        (status, _) => status,
    }
}

/// The words of a configuration file that cannot be used.
pub(crate) fn file_failure(error: &ConfigFileError) -> Failure {
    match error {
        ConfigFileError::Invalid(e) => Failure::File {
            field: e.field.clone(),
            reason: e.reason.clone(),
        },
        ConfigFileError::Syntax { line, message } => Failure::File {
            field: "connector.toml".to_owned(),
            reason: format!("line {line}: {message}"),
        },
        ConfigFileError::Io { source, .. } => Failure::File {
            field: "connector.toml".to_owned(),
            reason: source.to_string(),
        },
    }
}

fn setup_failure(error: &LocalSetupError, dir: &Path) -> Failure {
    match error {
        LocalSetupError::State(StateDirError::Locked(_)) => Failure::Other {
            text: format!("a running connector holds {}", dir.display()),
        },
        LocalSetupError::File(ConfigFileError::Io { source, .. }) => Failure::WriteFailed {
            cause: source.to_string(),
        },
        LocalSetupError::File(e) => file_failure(e),
        LocalSetupError::Invalid(e) => Failure::File {
            field: e.field.clone(),
            reason: e.reason.clone(),
        },
        other => Failure::WriteFailed {
            cause: other.to_string(),
        },
    }
}

/// What a Start gave.
pub(crate) struct Started {
    /// How the connector stands afterwards.
    pub(crate) status: LocalStatus,
    /// A connector answered already: nothing was started.
    pub(crate) already_running: bool,
}

fn refused(cause: Failure) -> Started {
    Started {
        status: LocalStatus::NotStarted { cause },
        already_running: false,
    }
}

/// Writes `settings` into `connector.toml` (the owner of a fresh directory first), starts the
/// program and waits for the pinned `Hello` (ADR 0107 decisions 4, 5 and 12).
pub(crate) fn start(
    deps: &Deps<'_>,
    process: &LocalProcess,
    record: Option<&PairingRecord>,
    settings: &LocalSettings,
    profile_name: &str,
) -> Started {
    if let Some(issue) = settings.issue() {
        return refused(Failure::Other {
            text: issue.start_cause().to_owned(),
        });
    }
    let dir = deps.state_dir;
    let keep = |r: &PairingRecord| {
        if let Err(e) = (deps.save_record)(r) {
            eprintln!("curvyo connector: the renewed token was not stored: {e}");
        }
    };
    let current = status(dir, process, record, &keep);
    #[allow(clippy::cast_possible_truncation)] // invariant: `issue()` kept the port to 1..=65535
    let port = settings.listen_port as u16;
    match decide_start(&current, port, port_in_use(port, settings.reachable)) {
        StartStep::AlreadyRunning { port } => {
            return Started {
                status: LocalStatus::Running {
                    port,
                    last_line: last_line(dir),
                },
                already_running: true,
            };
        }
        StartStep::Refuse(cause) => return refused(cause),
        StartStep::Spawn => {}
    }
    if let Err(cause) = write_settings(deps, settings, profile_name) {
        return refused(cause);
    }
    let child = match (deps.launch)(dir) {
        Ok(child) => child,
        Err(cause) => return refused(cause),
    };
    process.begin(child);
    // The record may have changed by the setup just made.
    let answer = wait_for_answer(deps, process, port);
    process.settle();
    Started {
        status: answer,
        already_running: false,
    }
}

/// The record is read again by the caller; here only the file and a fresh directory's owner.
fn write_settings(deps: &Deps<'_>, settings: &LocalSettings, name: &str) -> Result<(), Failure> {
    let dir = deps.state_dir;
    let existing = config_file::load(dir).map_err(|e| file_failure(&e))?;
    if existing
        .as_ref()
        .is_some_and(|old| !edits_controller(&old.controller))
    {
        return Err(Failure::Other {
            text: SET_WITH_CTL.to_owned(),
        });
    }
    if existing.is_none() && local_setup::is_fresh(dir) {
        (deps.store_ready)().map_err(|e| Failure::Other {
            text: format!("the pairing cannot be stored: {e}"),
        })?;
        let config = settings.apply(None, name);
        let made = local_setup::provision_owner(dir, &config, deps.client_name)
            .map_err(|e| setup_failure(&e, dir))?;
        let record = PairingRecord {
            spki: made.spki,
            token: made.token,
            connector_name: config.name,
        };
        if let Err(e) = (deps.save_record)(&record) {
            // Back to a fresh directory: an owner nobody holds is worse than none.
            let _ = state_dir::empty(dir);
            return Err(Failure::Other {
                text: format!("the pairing could not be stored: {e}"),
            });
        }
        return Ok(());
    }
    if let Some(old) = existing.as_ref().filter(|old| old.fixed)
        && let Some(field) =
            identity_change(old, &settings.apply(existing.clone(), &file_name_for(name)))
    {
        return Err(Failure::File {
            field,
            reason: FIXED_REASON.to_owned(),
        });
    }
    local_setup::update_config(dir, |old: Option<ConnectorConfig>| {
        settings.apply(old, &file_name_for(name))
    })
    .map(|_| ())
    .map_err(|e| setup_failure(&e, dir))
}

fn wait_for_answer(deps: &Deps<'_>, process: &LocalProcess, port: u16) -> LocalStatus {
    let until = Instant::now() + deps.wait;
    loop {
        // The owner's record was stored by `write_settings`; the caller's copy is read again at
        // the next status, so a start only needs to know that something of ours answers.
        let current = status(deps.state_dir, process, None, &|_| {});
        match current {
            LocalStatus::Starting => {}
            LocalStatus::OwnerNeeded { port } => {
                return LocalStatus::Running {
                    port,
                    last_line: last_line(deps.state_dir),
                };
            }
            other => return other,
        }
        if Instant::now() >= until {
            return LocalStatus::NotStarted {
                cause: Failure::NoAnswer {
                    port,
                    last_line: last_line(deps.state_dir),
                },
            };
        }
        std::thread::sleep(POLL);
    }
}

/// What a Stop gave.
pub(crate) struct Stopped {
    /// How the connector stands afterwards.
    pub(crate) status: LocalStatus,
    /// A job runs and the connector kept it: the tab asks, then calls again with `true`.
    pub(crate) job_running: bool,
}

/// Sends `Shutdown { stop_running }` as the owner and waits for the process to end.
pub(crate) fn stop(
    dir: &Path,
    wait: Duration,
    process: &LocalProcess,
    (record, keep): (Option<&PairingRecord>, Keep<'_>),
    stop_running: bool,
) -> Stopped {
    let current = status(dir, process, record, keep);
    let (LocalStatus::Running { port, .. }, Some(record)) = (&current, record) else {
        return Stopped {
            status: current,
            job_running: false,
        };
    };
    let port = *port;
    let address = SocketAddr::from(([127, 0, 0, 1], port)).to_string();
    let until = Instant::now() + wait;
    let answer = connect_on(&address, port, PinMode::Expect(record.spki), PROBE_TIMEOUT)
        .and_then(|mut c| {
            let answer = c.auth(&record.token, until);
            keep_renewed(record, &mut c, keep);
            answer.map(|_| c)
        })
        .and_then(|mut c| c.request(&Message::Shutdown { stop_running }, until));
    let kept = |status, job_running| Stopped {
        status,
        job_running,
    };
    match answer {
        Ok(Message::ShuttingDown) => {}
        Ok(Message::Error {
            code: ErrorCode::WrongState,
            ..
        }) => return kept(current, true),
        Ok(Message::Error {
            code: ErrorCode::OwnerRequired,
            ..
        }) => return kept(LocalStatus::OwnerNeeded { port }, false),
        Ok(_) | Err(_) => return kept(status(dir, process, Some(record), keep), false),
    }
    while local_setup::is_held(dir) {
        if Instant::now() >= until {
            return kept(
                LocalStatus::NotStarted {
                    cause: Failure::DidNotStop,
                },
                false,
            );
        }
        std::thread::sleep(POLL);
    }
    process.forget();
    kept(status(dir, process, Some(record), keep), false)
}

#[cfg(test)]
#[path = "connector_local_tests.rs"]
mod tests;
