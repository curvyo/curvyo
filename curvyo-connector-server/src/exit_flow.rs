//! How the program ends after a termination signal (`specs/yccg-cloud` criterion 124, ADR m3wr
//! J9): the first signal lets a running or paused job finish, a second one stops it safely.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use curvyo_connector_core::{JobResult, State};
use curvyo_connector_io::hub::ExitReason;
use curvyo_connector_io::server::RunningServer;

/// How often the main thread looks whether the job ended while it waits for a second signal.
const LOOK: Duration = Duration::from_millis(100);

/// How the wait after a first signal ended.
pub enum After {
    /// The job ended by itself, or there was none: exit.
    Exit,
    /// A second signal (`None`) or an owner's `Shutdown` (`Some(owner)`): stop the job, then
    /// exit.
    Stop(Option<String>),
    /// An owner's `Reset` while the job ran.
    Reset {
        /// The owner.
        by: String,
    },
}

/// The end word of the job that just ended.
fn end_word(server: &RunningServer) -> &'static str {
    match server.state() {
        State::Done {
            result: JobResult::Completed,
        } => "completed",
        State::Done {
            result: JobResult::Stopped,
        } => "stopped",
        State::Done {
            result: JobResult::Failed,
        } => "failed",
        _ => "ended",
    }
}

/// After the first signal with `job` running: waits for its end or the next exit request.
pub fn wait_for_job(server: &RunningServer, exits: &Receiver<ExitReason>, job: &str) -> After {
    loop {
        match exits.recv_timeout(LOOK) {
            Ok(ExitReason::Signal) => return After::Stop(None),
            Ok(ExitReason::Shutdown { by }) => return After::Stop(Some(by)),
            Ok(ExitReason::Reset { by }) => return After::Reset { by },
            Err(RecvTimeoutError::Timeout) if server.exit_would_stop() => {}
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                println!("{job} {}; exiting", end_word(server));
                return After::Exit;
            }
        }
    }
}

/// The safe stop of G16 (at most `EXIT_STOP`): a second signal (`owner` is `None`) or an
/// owner's `Shutdown`.
pub fn stop_now(server: &RunningServer, owner: Option<&str>) -> Option<String> {
    let name = match owner {
        Some(by) => server.stop_for_owner_exit(by)?,
        None => server.stop_for_exit()?,
    };
    println!("Stopping {name}");
    server.await_exit_stop();
    Some(name)
}
