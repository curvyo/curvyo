//! How the program ends after a termination signal (`specs/yccg-cloud` criterion 124, ADR m3wr
//! J9): the first signal lets a running or paused job finish, a second one stops it safely.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use curvyo_connector_io::connector::{ExitReason, Finishing};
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

/// After the first signal with `jobs` running: waits for the end of all or the next exit request.
pub fn wait_for_jobs(
    server: &RunningServer,
    exits: &Receiver<ExitReason>,
    jobs: &Finishing,
) -> After {
    loop {
        match exits.recv_timeout(LOOK) {
            Ok(ExitReason::Signal) => return After::Stop(None),
            Ok(ExitReason::Shutdown { by }) => return After::Stop(Some(by)),
            Ok(ExitReason::Reset { by }) => return After::Reset { by },
            Err(RecvTimeoutError::Timeout) if server.exit_would_stop() => {}
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                println!("{}; exiting", jobs.ends());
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
