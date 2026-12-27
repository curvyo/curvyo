//! A Duet (`RepRapFirmware`) controller in pure Rust, a test double in the virtual GRBL's style
//! (`specs/bkdk-canonical-machine-interface` S3j-C10 to C13, ADR fmbs): it takes the bytes a
//! client writes to its web port and the time the caller lets pass, and returns the HTTP/1.1
//! responses. It serves `rr_connect` (with a session key), `rr_upload`, `rr_download`,
//! `rr_gcode` (`M32`, `M24`, `M25`, `M0`, `M112`, `M999`), `rr_reply` and `rr_model` for
//! `state.status`, `job` and `move.axes`; `M226` in a file pauses it. Bodies are
//! `Content-Length` only. It runs in two transport modes: keep-alive, and a close after every
//! response. Motion is the virtual Smoothie's engine (itself the virtual GRBL's parse, arc and
//! planner functions); the moves it ran are logged with their times. No I/O and no clock of
//! its own: it builds for wasm32.
//!
//! **A double, not firmware.** The words come from the `Duet3D` wiki as the ADR cites them
//! ("HTTP requests", "Object model"); `M32`, `M24`, `M25`, `M0`, `M226` and `M453` are as
//! remembered, and what the pages do not say is an assumption named in `job.rs` and `http.rs`.
//! None of it is verified against a real board.

mod http;
mod job;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::virtual_smoothie::{Executed, VirtualSmoothie};

/// `state.status` as the double reports it (the words of the object model).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Nothing runs.
    Idle,
    /// A file runs.
    Processing,
    /// A pause was asked for; the queued moves run out first.
    Pausing,
    /// The file waits for `M24` (after `M25` or an `M226` line).
    Paused,
    /// `M0` was taken; the job is dropped at the next `advance`.
    Cancelling,
    /// `M112`: nothing runs until `M999`.
    Halted,
}

impl Status {
    /// The word of `state.status`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Processing => "processing",
            Self::Pausing => "pausing",
            Self::Paused => "paused",
            Self::Cancelling => "cancelling",
            Self::Halted => "halted",
        }
    }
}

/// The file that runs.
#[derive(Debug, Clone)]
struct Run {
    name: String,
    text: String,
    /// The reader's place: the bytes fed to the motion engine so far.
    offset: usize,
}

/// How the last file ended (`job.lastFile*`).
#[derive(Debug, Clone, Default)]
struct Last {
    name: Option<String>,
    aborted: bool,
    cancelled: bool,
}

/// The virtual Duet board.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // the board's independent switches.
pub struct VirtualDuet {
    board: VirtualSmoothie,
    keep_alive: bool,
    rx: Vec<u8>,
    out: Vec<u8>,
    closed: bool,
    password: String,
    /// `Some` from 3.5-b4 on: the key `rr_connect` hands out and later requests must carry.
    session_key: Option<u32>,
    connected: bool,
    sessions_full: bool,
    files: BTreeMap<String, Vec<u8>>,
    reply: String,
    reply_age: f64,
    status: Status,
    run: Option<Run>,
    last: Last,
    homed: bool,
    axes: [(f64, f64); 3],
    corrupt_readback: bool,
    refuse_uploads: bool,
    error_at_line: Option<usize>,
    /// Every request line received, e.g. `GET /rr_model?key=state.status&flags=d99v`.
    pub requests: Vec<String>,
    /// Every G-code line `rr_gcode` took with the status the board had when it arrived.
    pub gcodes: Vec<(Status, String)>,
}

impl VirtualDuet {
    /// A board just powered up, idle, homed, serving keep-alive (`true`) or closing after each
    /// response (`false`); its password is the default `reprap` and it issues a session key.
    #[must_use]
    pub fn new(keep_alive: bool) -> Self {
        Self {
            board: VirtualSmoothie::new(""),
            keep_alive,
            rx: Vec::new(),
            out: Vec::new(),
            closed: false,
            password: "reprap".to_owned(),
            session_key: Some(1_000_001),
            connected: false,
            sessions_full: false,
            files: BTreeMap::new(),
            reply: String::new(),
            reply_age: 0.0,
            status: Status::Idle,
            run: None,
            last: Last::default(),
            homed: true,
            axes: [(0.0, 300.0), (0.0, 200.0), (0.0, 60.0)],
            corrupt_readback: false,
            refuse_uploads: false,
            error_at_line: None,
            requests: Vec::new(),
            gcodes: Vec::new(),
        }
    }

    /// Asks for `password` at `rr_connect` (`err 1` otherwise).
    pub fn require_password(&mut self, password: &str) {
        password.clone_into(&mut self.password);
    }

    /// Older firmware: no `sessionKey` in the answer and none to send.
    pub fn without_session_key(&mut self) {
        self.session_key = None;
    }

    /// Every session is taken: `rr_connect` answers `err 2`.
    pub fn fill_sessions(&mut self) {
        self.sessions_full = true;
    }

    /// The session ends (a timeout): the next request is `401` until `rr_connect` again.
    pub fn expire_session(&mut self) {
        self.connected = false;
    }

    /// The axes are not homed (`move.axes[].homed` is false).
    pub fn set_unhomed(&mut self) {
        self.homed = false;
    }

    /// `rr_download` returns the file with its last byte changed.
    pub fn corrupt_readback(&mut self) {
        self.corrupt_readback = true;
    }

    /// `rr_upload` answers `{"err":1}` and stores nothing.
    pub fn refuse_uploads(&mut self) {
        self.refuse_uploads = true;
    }

    /// The limits `move.axes` reports, `(min, max)` for X, Y and Z.
    pub fn set_axes(&mut self, axes: [(f64, f64); 3]) {
        self.axes = axes;
    }

    /// Scripts an `Error:` reply for the `line`-th line of the next file (from 1): it is not
    /// run, and the file goes on, as a board that only reports it.
    pub fn script_error_at_line(&mut self, line: usize) {
        self.error_at_line = Some(line);
    }

    /// Whether the board closed the connection (close mode, or the client asked for it); bytes
    /// written meanwhile are lost until `accept`.
    #[must_use]
    pub fn closed(&self) -> bool {
        self.closed
    }

    /// A new connection: the board forgets half a request, the session stays.
    pub fn accept(&mut self) {
        self.rx.clear();
        self.closed = false;
    }

    /// The file `name` as the board holds it (`0:/gcodes/...`).
    #[must_use]
    pub fn file(&self, name: &str) -> Option<&[u8]> {
        self.files.get(name).map(Vec::as_slice)
    }

    /// `state.status` now.
    #[must_use]
    pub fn status(&self) -> Status {
        self.status
    }

    /// Every move finished, in order.
    #[must_use]
    pub fn executed(&self) -> &[Executed] {
        &self.board.executed
    }

    /// The head's machine position.
    #[must_use]
    pub fn position(&self) -> [f64; 3] {
        self.board.position()
    }

    /// Takes what the board wrote since the last call.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }
}
