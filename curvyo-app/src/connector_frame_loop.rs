//! The looped frame (`specs/0140` slice 3a, adrs P2, ADR zc4t): one connection per profile,
//! opened by a Frame press with Loop on and kept alive by the webview's own calls, that carries
//! the newest replacement and the release, and stays open through the last lap until the
//! webview closes it. Rust sends no keep-alive of its own, so a frozen webview or a closed app
//! stops the frame at the connector, its last lap too.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use curvyo_connector_core::Uuid;
use curvyo_connector_core::{Message, RejectReason};
use curvyo_connector_io::client::{Connection, DEFAULT_PORT};
use curvyo_connector_io::job_send::{SendError, new_job_id};
use serde::Deserialize;
use tauri::ipc::Request;
use tauri::{AppHandle, State};

use crate::connector::{ConnectorState, load_record};
use crate::connector_frame::answer_of;
use crate::connector_link::{CommandAnswer, LinkError};
use crate::device_keys::OpenStore;
use crate::raw_ipc::call_args;

/// The longest the connector may take to take a frame of the loop.
const LOOP_TIMEOUT: Duration = Duration::from_secs(5);

/// One running loop: its connection, the id it started with, and the newest replacement asked.
struct LoopLink {
    connection: Mutex<Connection>,
    loop_id: Uuid,
    /// Counts the replacements asked; one that a newer one overtook before it went out is
    /// dropped, so no frame older than the last change is sent after a newer one is ready.
    wanted: AtomicU64,
    /// The release went out: the lap that runs is the last, nothing replaces it.
    released: AtomicBool,
}

/// The open loops, by profile.
#[derive(Default)]
pub(crate) struct FrameLoops(Mutex<HashMap<String, Arc<LoopLink>>>);

impl FrameLoops {
    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<LoopLink>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn get(&self, profile_id: &str) -> Option<Arc<LoopLink>> {
        self.map().get(profile_id).cloned()
    }

    /// Starts a loop with the frame `text` on `connection`, which was just opened; it stays
    /// open only when the connector took the frame. A connector whose `Welcome` did not
    /// announce the loop is `Unsupported`, and nothing is sent.
    fn start(&self, profile_id: &str, mut connection: Connection, text: &str) -> CommandAnswer {
        if !connection.greeting.frame.is_some_and(|f| f.looped) {
            return CommandAnswer::Unsupported;
        }
        // A loop of this profile that was never released ends with its connection.
        self.map().remove(profile_id);
        let Ok(loop_id) = new_job_id() else {
            return no_random();
        };
        match connection.send_frame_loop(loop_id, None, text, Instant::now() + LOOP_TIMEOUT) {
            Ok(_) => {
                let link = LoopLink {
                    connection: Mutex::new(connection),
                    loop_id,
                    wanted: AtomicU64::new(0),
                    released: AtomicBool::new(false),
                };
                self.map().insert(profile_id.to_owned(), Arc::new(link));
                CommandAnswer::Done
            }
            Err(error) => answer_of(error),
        }
    }

    /// The frame `text` replaces the loop's at its next lap end; a replacement that a newer one
    /// overtook is dropped unsent (`Done`). Without a loop, `WrongState`.
    pub(crate) fn replace(&self, profile_id: &str, text: &str) -> CommandAnswer {
        let Some(link) = self
            .get(profile_id)
            .filter(|l| !l.released.load(Ordering::SeqCst))
        else {
            return CommandAnswer::WrongState;
        };
        let mine = link.wanted.fetch_add(1, Ordering::SeqCst) + 1;
        let mut connection = link
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if link.wanted.load(Ordering::SeqCst) != mine {
            return CommandAnswer::Done;
        }
        let Ok(job_id) = new_job_id() else {
            return no_random();
        };
        let deadline = Instant::now() + LOOP_TIMEOUT;
        match connection.send_frame_loop(job_id, Some(link.loop_id), text, deadline) {
            Ok(_) => CommandAnswer::Done,
            Err(SendError::Rejected(RejectReason::Busy)) => CommandAnswer::WrongState,
            Err(SendError::Client(error)) => {
                drop(connection);
                self.map().remove(profile_id);
                CommandAnswer::from_error(error)
            }
            Err(error) => answer_of(error),
        }
    }

    /// One keep-alive of the profile's loop. The connection is read empty each time, so the
    /// connector's statuses never pile up; an `Error` or a lost connection ends the loop here.
    pub(crate) fn keep(&self, profile_id: &str) -> CommandAnswer {
        let Some(link) = self.get(profile_id) else {
            return CommandAnswer::WrongState;
        };
        let mut connection = link
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let keep = Message::FrameKeep {
            job_id: link.loop_id,
        };
        let sent = connection.send(&keep);
        match sent.and_then(|()| crate::connector_jog::drain(&mut connection)) {
            Ok(()) => CommandAnswer::Done,
            Err(e) => {
                drop(connection);
                self.map().remove(profile_id);
                CommandAnswer::from_error(e)
            }
        }
    }

    /// The release: `FrameLoopEnd` at once (the connector finishes the lap). The connection
    /// stays open, kept alive, until the webview closes it once the state leaves Framing. No
    /// loop answers `Done`.
    pub(crate) fn end(&self, profile_id: &str) -> CommandAnswer {
        let Some(link) = self.get(profile_id) else {
            return CommandAnswer::Done;
        };
        if link.released.swap(true, Ordering::SeqCst) {
            return CommandAnswer::Done;
        }
        let mut connection = link
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let sent = connection.send(&Message::FrameLoopEnd {
            job_id: link.loop_id,
        });
        match sent.and_then(|()| crate::connector_jog::drain(&mut connection)) {
            Ok(()) => CommandAnswer::Done,
            Err(e) => {
                drop(connection);
                self.map().remove(profile_id);
                CommandAnswer::from_error(e)
            }
        }
    }

    /// The loop's connection closes: after its last lap ended, or as the frame stop when the
    /// footer leaves while it runs. No loop answers `Done`.
    pub(crate) fn close(&self, profile_id: &str) -> CommandAnswer {
        if let Some(link) = self.map().remove(profile_id) {
            link.connection
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .close();
        }
        CommandAnswer::Done
    }
}

fn no_random() -> CommandAnswer {
    CommandAnswer::Failed {
        error: LinkError::other(&"no random bytes are available"),
    }
}

/// The arguments besides the frame text.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoopArgs {
    profile_id: String,
    #[serde(default)]
    address: String,
}

fn text_of(request: &Request<'_>) -> Result<(LoopArgs, String), CommandAnswer> {
    let failed = |detail: &str| CommandAnswer::Failed {
        error: LinkError::other(&detail),
    };
    let (args, bytes): (LoopArgs, Vec<u8>) = call_args(request).map_err(|d| failed(&d))?;
    let text = String::from_utf8(bytes).map_err(|_| failed("the frame text is not UTF-8"))?;
    Ok((args, text))
}

/// Frame with Loop on: the raw body is the frame text of the page (`WasmSession::frame_bytes`).
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_frame_loop_start(
    app: AppHandle,
    open: State<'_, OpenStore>,
    connector: State<'_, ConnectorState>,
    request: Request<'_>,
) -> CommandAnswer {
    let (args, text) = match text_of(&request) {
        Ok(parsed) => parsed,
        Err(answer) => return answer,
    };
    let record = match load_record(&app, &open, &args.profile_id, &args.address) {
        Ok(record) => record,
        Err(error) => return CommandAnswer::Failed { error },
    };
    let keep = crate::connector_token::keeper(&app, &open, &args.profile_id, &args.address);
    match crate::connector_token::open_record(&args.address, DEFAULT_PORT, &record, &keep) {
        Ok((connection, _)) => connector
            .frame_loops
            .start(&args.profile_id, connection, &text),
        Err(e) => CommandAnswer::Failed { error: e.into() },
    }
}

/// A changed page while the loop runs: the raw body is the new frame text.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_frame_loop_replace(
    connector: State<'_, ConnectorState>,
    request: Request<'_>,
) -> CommandAnswer {
    match text_of(&request) {
        Ok((args, text)) => connector.frame_loops.replace(&args.profile_id, &text),
        Err(answer) => answer,
    }
}

/// One keep-alive of the loop (the webview sends it every 250 ms).
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_frame_loop_keep(
    connector: State<'_, ConnectorState>,
    profile_id: String,
) -> CommandAnswer {
    connector.frame_loops.keep(&profile_id)
}

/// The Loop toggle was released: the lap that runs is the last, kept alive still.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_frame_loop_end(
    connector: State<'_, ConnectorState>,
    profile_id: String,
) -> CommandAnswer {
    connector.frame_loops.end(&profile_id)
}

/// The loop's connection closes (the state left Framing, or the footer left).
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_frame_loop_close(
    connector: State<'_, ConnectorState>,
    profile_id: String,
) -> CommandAnswer {
    connector.frame_loops.close(&profile_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_connector_core::State as JobState;
    use curvyo_connector_io::client::{CONNECT_TIMEOUT, connect, open_paired};
    use curvyo_connector_io::hub::{ControllerChoice, FakeSettings};
    use curvyo_connector_io::pin_verifier::PinMode;
    use curvyo_connector_io::record::PairingRecord;
    use curvyo_connector_io::server::{RunningServer, ServerConfig};

    const FRAME: &str = "G21\nG90\nM5\nM9\nG1 X5.000 Y0.000 F3000 S0\nG1 X0.000 Y0.000 F3000 S0\n";
    const MOVED: &str = "G21\nG90\nM5\nM9\nG1 X6.000 Y0.000 F3000 S0\nG1 X0.000 Y0.000 F3000 S0\n";

    fn rig() -> (RunningServer, tempfile::TempDir, PairingRecord) {
        let dir = tempfile::tempdir().unwrap();
        let server = RunningServer::start(&ServerConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 20,
                alarm_at_line: None,
            }),
            require_local_start: false,
            connector_name: "Test connector".to_owned(),
            issue_code: false,
        })
        .unwrap();
        let record = connect(
            &server.addr().to_string(),
            PinMode::Capture,
            CONNECT_TIMEOUT,
        )
        .unwrap()
        .pair(
            &server.current_code().unwrap(),
            "test app",
            Instant::now() + CONNECT_TIMEOUT,
        )
        .unwrap();
        (server, dir, record)
    }

    fn open(server: &RunningServer, record: &PairingRecord) -> (Connection, JobState) {
        let (connection, status) = open_paired(
            &server.addr().to_string(),
            record.spki,
            &record.token,
            CONNECT_TIMEOUT,
        )
        .unwrap();
        (connection, crate::connector::job_state(&status))
    }

    #[test]
    fn c1_c4_a_loop_is_kept_replaced_and_released_on_its_own_connection() {
        let (server, _dir, record) = rig();
        let loops = FrameLoops::default();
        let (connection, _) = open(&server, &record);
        assert_eq!(loops.start("p", connection, FRAME), CommandAnswer::Done);
        assert_eq!(open(&server, &record).1, JobState::Framing);
        for _ in 0..3 {
            assert_eq!(loops.keep("p"), CommandAnswer::Done);
        }
        assert_eq!(loops.replace("p", MOVED), CommandAnswer::Done);
        assert_eq!(loops.keep("p"), CommandAnswer::Done);
        assert_eq!(open(&server, &record).1, JobState::Framing);
        assert_eq!(loops.end("p"), CommandAnswer::Done);
        // After the release the last lap is kept alive here until it ends; nothing replaces it.
        assert_eq!(loops.replace("p", MOVED), CommandAnswer::WrongState);
        assert_eq!(loops.end("p"), CommandAnswer::Done);
        let until = Instant::now() + CONNECT_TIMEOUT;
        while open(&server, &record).1 == JobState::Framing {
            assert!(Instant::now() < until, "the last lap ended");
            assert_eq!(loops.keep("p"), CommandAnswer::Done);
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(loops.close("p"), CommandAnswer::Done);
        assert_eq!(loops.keep("p"), CommandAnswer::WrongState);
        assert_eq!(open(&server, &record).1, JobState::Idle);
    }

    #[test]
    fn c3_closing_in_the_last_lap_is_the_frame_stop() {
        let (server, _dir, record) = rig();
        let loops = FrameLoops::default();
        let (connection, _) = open(&server, &record);
        assert_eq!(loops.start("p", connection, FRAME), CommandAnswer::Done);
        assert_eq!(loops.end("p"), CommandAnswer::Done);
        assert_eq!(loops.close("p"), CommandAnswer::Done);
        let until = Instant::now() + CONNECT_TIMEOUT;
        while open(&server, &record).1 == JobState::Framing {
            assert!(Instant::now() < until, "the close stopped the last lap");
        }
    }

    #[test]
    fn c3_a_dropped_loop_connection_stops_the_frame_at_the_connector() {
        let (server, _dir, record) = rig();
        let loops = FrameLoops::default();
        let (connection, _) = open(&server, &record);
        assert_eq!(loops.start("p", connection, FRAME), CommandAnswer::Done);
        drop(loops);
        let until = Instant::now() + CONNECT_TIMEOUT;
        while open(&server, &record).1 == JobState::Framing {
            assert!(
                Instant::now() < until,
                "the closed connection stopped the loop"
            );
        }
    }

    #[test]
    fn c1_a_connector_that_announces_no_loop_is_unsupported_and_nothing_is_sent() {
        let (server, _dir, record) = rig();
        let loops = FrameLoops::default();
        let (mut connection, _) = open(&server, &record);
        connection.greeting.frame = None;
        assert_eq!(
            loops.start("p", connection, FRAME),
            CommandAnswer::Unsupported
        );
        assert_eq!(open(&server, &record).1, JobState::Idle);
        assert_eq!(loops.keep("p"), CommandAnswer::WrongState);
    }
}
