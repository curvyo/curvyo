//! How the virtual Duet runs a file: `M32` starts it, the reader feeds its lines to the motion
//! engine as the planner has room, and `state.status` follows what the board does.
//!
//! Assumptions (the wiki pages do not say; unverified against a board): `M32` is taken only
//! when the board is idle; `M25` first shows `pausing` and `paused` once the queued moves have
//! run out; `M24` resumes at once; an `M226` line pauses the file after the moves before it;
//! `M0` stops a running or paused file (the double logs the status it arrived in, so a test
//! can tell which one the client chose) and the status is `cancelling` until the next
//! `advance`; `M112` halts until `M999`; a line the engine refuses becomes an `Error:` reply
//! and the file goes on; `M453` is taken and does nothing; `rr_reply` is dropped after 1 s;
//! `job.filePosition` is the reader's byte, ahead of the motion.

use std::fmt::Write as _;

use super::{Last, Run, Status, VirtualDuet};
use crate::gcode_line::strip;

impl VirtualDuet {
    /// Lets `seconds` pass: the file's lines are read while the planner has room and the moves
    /// run. Returns what the board wrote meanwhile.
    pub fn advance(&mut self, seconds: f64) -> Vec<u8> {
        let mut left = seconds.max(0.0);
        self.reply_age += left;
        if self.reply_age > 1.0 {
            self.reply.clear();
        }
        loop {
            self.settle();
            if !self.busy() || left <= 0.0 {
                break;
            }
            let step = left.min(0.05);
            let out = self.board.advance(step);
            self.collect(&out);
            left -= step;
        }
        self.take_output()
    }

    fn busy(&self) -> bool {
        matches!(self.status, Status::Processing | Status::Pausing)
    }

    /// Reads lines, ends the file or settles a pause, whichever is due.
    fn settle(&mut self) {
        if self.status == Status::Cancelling {
            self.board.receive(b"abort\n");
            self.board.advance(0.0);
            self.finish(false, true);
        }
        if self.status == Status::Processing {
            self.feed();
            let at_end = self.run.as_ref().is_some_and(|r| r.offset >= r.text.len());
            if at_end && self.status == Status::Processing && self.board.drained() {
                self.finish(false, false);
            }
        }
        if self.status == Status::Pausing && self.board.drained() {
            self.status = Status::Paused;
        }
    }

    /// Feeds lines to the engine while it has room; `M226` stops the reader.
    fn feed(&mut self) {
        while self.status == Status::Processing && self.board.has_room() {
            let Some(run) = self.run.as_mut() else {
                return;
            };
            let rest = &run.text[run.offset..];
            if rest.is_empty() {
                return;
            }
            let len = rest.find('\n').map_or(rest.len(), |i| i + 1);
            let line = rest[..len].trim_end().to_owned();
            run.offset += len;
            let code = strip(&line).to_ascii_uppercase();
            let pause = code == "M226";
            // The engine counts lines, so a word it does not know goes in as a blank one.
            let send = if pause || code == "M453" { "" } else { &line };
            self.board.receive(format!("{send}\n").as_bytes());
            let out = self.board.advance(0.0);
            self.collect(&out);
            if pause {
                self.status = Status::Pausing;
            }
        }
    }

    /// The engine's `error:` lines become `Error:` replies.
    fn collect(&mut self, out: &[u8]) {
        for line in String::from_utf8_lossy(out).lines() {
            if let Some(text) = line.strip_prefix("error:") {
                let _ = writeln!(self.reply, "Error: {text}");
                self.reply_age = 0.0;
            }
        }
    }

    fn finish(&mut self, aborted: bool, cancelled: bool) {
        if let Some(run) = self.run.take() {
            self.last = Last {
                name: Some(run.name),
                aborted,
                cancelled,
            };
        }
        self.status = Status::Idle;
    }

    fn error(&mut self, text: &str) {
        let _ = writeln!(self.reply, "Error: {text}");
        self.reply_age = 0.0;
    }

    /// One line from `rr_gcode`.
    pub(super) fn gcode_request(&mut self, text: &str) {
        let line = text.trim();
        self.gcodes.push((self.status, line.to_owned()));
        let upper = line.to_ascii_uppercase();
        match upper.split_whitespace().next().unwrap_or("") {
            "M32" => self.start(line[3..].trim().trim_matches('"')),
            "M24" => {
                if matches!(self.status, Status::Paused | Status::Pausing) {
                    self.status = Status::Processing;
                }
            }
            "M25" => {
                if self.status == Status::Processing {
                    self.status = Status::Pausing;
                }
            }
            "M0" => {
                if matches!(
                    self.status,
                    Status::Processing | Status::Pausing | Status::Paused
                ) {
                    self.status = Status::Cancelling;
                }
            }
            "M112" => {
                self.board.receive(&[0x18]);
                self.finish(true, false);
                self.status = Status::Halted;
            }
            "M999" => {
                if self.status == Status::Halted {
                    self.board.receive(b"M999\n");
                    self.board.advance(0.0);
                    self.status = Status::Idle;
                }
            }
            _ if self.status == Status::Idle => {
                self.board.receive(format!("{line}\n").as_bytes());
                let out = self.board.advance(0.0);
                self.collect(&out);
            }
            _ => self.error("the board is busy"),
        }
    }

    fn start(&mut self, name: &str) {
        if self.status != Status::Idle {
            self.error("M32: a file is already running");
            return;
        }
        let Some(bytes) = self.files.get(name) else {
            self.error(&format!("M32: cannot open file {name}"));
            return;
        };
        let text = String::from_utf8_lossy(bytes).into_owned();
        if let Some(n) = self.error_at_line.take() {
            self.board.script_error_at_line(self.board.lines.len() + n);
        }
        self.run = Some(Run {
            name: name.to_owned(),
            text,
            offset: 0,
        });
        self.status = Status::Processing;
    }
}
