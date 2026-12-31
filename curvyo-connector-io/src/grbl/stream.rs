//! One job streaming to GRBL (`specs/0127` G6, G8 to G11): the prepared lines, what is in flight,
//! the hold and the running time without pauses. Pure: time comes in as `at`.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use curvyo_connector_core::distance_word;

use crate::grbl::flow::Flow;
use crate::grbl::pins::PinSet;
use crate::grbl::prepare::{is_system, is_tool_change};

/// Where the job stands with GRBL's feed hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// Lines go out.
    Running,
    /// `Pause` arrived while the job's `$H` is in flight: nothing written, the hold is sent when
    /// GRBL answers the `$H` (`specs/0133` P4).
    Deferred,
    /// `!` sent; `Paused` once GRBL reports `Hold:0`, dropped after the time if there is one
    /// (`0127` G29); the `!` sent after `$H`'s answer has none and is never dropped.
    Requested(Option<Duration>),
    /// GRBL holds; `spindle_stopped` when the connector sent Toggle Spindle Stop (`$32=0`).
    Held {
        /// The connector switched the spindle off for the hold.
        spindle_stopped: bool,
    },
    /// grblHAL stands in its `Tool` state at the job's `M6` and waits for a cycle start (`~`);
    /// `Resuming` follows the `~`.
    Tool,
    /// `~` sent; `Running` once GRBL reports `Run` or `Idle`.
    Resuming,
    /// The next line is a tool change's `M0`, which is not sent (`specs/0161` 99, adrs CN41):
    /// `reported` once GRBL stood Idle with every line before it answered; `moved` once a jog
    /// or Home ran in the hold.
    Change {
        /// The hold was reported to the job machine.
        reported: bool,
        /// The head moved during the hold.
        moved: bool,
    },
}

/// The job.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // independent stream flags, each read on its own
pub struct Stream {
    lines: Vec<String>,
    next: usize,
    /// Answered lines a looped frame dropped from the front (`append`): `lines[0]` is line
    /// `dropped` of the stream.
    dropped: usize,
    flow: Flow,
    /// The hold state.
    pub hold: Hold,
    /// A `$` line is in flight: nothing else is sent until it is answered.
    system: bool,
    /// A tool change (`M6`, `T<n>`) is in flight: nothing is sent behind it until GRBL answers,
    /// so a refusal leaves no job line queued that would move with the wrong tool (S9-C8).
    changing: bool,
    /// How many of the job's `M6` lines grblHAL's Tool state has held so far.
    tool_holds: usize,
    ran: Duration,
    last: Duration,
    /// The report count when the last line was answered: the next `Idle` report completes it.
    pub finished_at_report: Option<u64>,
    /// A restart from a line: the entry lines that come first, owed but no job line.
    entry: usize,
    /// The job line of the first line after the entry (1 for a whole job).
    first_line: u32,
    /// The add-ons this job drives: their markers by job line (ADR gy9m R5); empty for a job
    /// without hooks, a frame, or once every add-on was skipped.
    markers: BTreeMap<u32, (String, u8)>,
    /// Nothing goes out until the add-ons' `start` (and a restart's values) ran.
    addon_gate: bool,
    /// The marker whose `set` the stream waits for, every line before it answered.
    addon_due: Option<(String, u8)>,
    /// A line with `G91` was written since the controller last asked (`take_sent_relative`).
    sent_relative: bool,
    /// The pin words in flight, by job line (`specs/bkdk` S2b-C13).
    pin_flight: VecDeque<(u32, PinSet)>,
    /// The pin words written since the controller last asked (`take_written_pins`).
    written_pins: Vec<PinSet>,
    /// The pin word the last answered line was.
    answered_pin: Option<PinSet>,
}

/// What the stream waits for from the add-on hooks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddonWait {
    /// The job's `start` calls, before its first line.
    Gate,
    /// The `set` of a marker, every line before it answered.
    Set(String, u8),
}

impl Stream {
    /// The prepared lines of a job started at `at`.
    #[must_use]
    pub fn new(lines: Vec<String>, at: Duration) -> Self {
        Self {
            lines,
            dropped: 0,
            next: 0,
            flow: Flow::default(),
            hold: Hold::Running,
            system: false,
            changing: false,
            tool_holds: 0,
            ran: Duration::ZERO,
            last: at,
            finished_at_report: None,
            entry: 0,
            first_line: 1,
            markers: BTreeMap::new(),
            addon_gate: false,
            addon_due: None,
            sent_relative: false,
            pin_flight: VecDeque::new(),
            written_pins: Vec::new(),
            answered_pin: None,
        }
    }

    /// Whether a line of the job sets a tool length offset (`G43`, `G43.1`).
    #[must_use]
    pub fn sets_tool_length(&self) -> bool {
        self.lines.iter().any(|l| l.contains("G43"))
    }

    /// Holds the stream for add-on hooks: the job waits for `start`, and each marker of `markers`
    /// (job line, add-on, value) waits for its `set`. Without markers nothing changes.
    pub fn hold_for_addons(&mut self, markers: BTreeMap<u32, (String, u8)>) {
        self.addon_gate = true;
        self.markers = markers;
    }

    /// What the stream waits for from the hooks, if anything.
    #[must_use]
    pub fn addon_wait(&self) -> Option<AddonWait> {
        if self.addon_gate {
            return Some(AddonWait::Gate);
        }
        self.addon_due
            .clone()
            .map(|(id, value)| AddonWait::Set(id, value))
    }

    /// The awaited calls succeeded (or were skipped): the gate opens, a due marker counts as
    /// answered without being sent.
    pub fn addon_passed(&mut self) {
        if self.addon_gate {
            self.addon_gate = false;
        } else if self.addon_due.take().is_some() {
            let job_line = self.job_line(self.next);
            self.flow.push(job_line, 0);
            self.next += 1;
        }
    }

    /// Every add-on is skipped for the rest of the job: markers pass as the empty lines they are.
    pub fn skip_addons(&mut self) {
        self.markers.clear();
    }

    /// A restart from `first_line` (`specs/0118` 2e, adrs R9): the `entry` lines, then `lines`,
    /// the job's lines from `first_line` on. The entry lines count no job line.
    #[must_use]
    pub fn new_at(entry: Vec<String>, lines: Vec<String>, first_line: u32, at: Duration) -> Self {
        let count = entry.len();
        let mut all = entry;
        all.extend(lines);
        Self {
            entry: count,
            first_line: first_line.max(1),
            ..Self::new(all, at)
        }
    }

    /// The job line of the line at `index` of the stream; an entry line is its restart line's.
    fn job_line(&self, index: usize) -> u32 {
        let past = (index + self.dropped).saturating_sub(self.entry);
        let past = u32::try_from(past).unwrap_or(u32::MAX);
        self.first_line.saturating_add(past)
    }

    /// Whether every entry line was answered (a restart reached its own lines' turn).
    #[must_use]
    pub fn entry_answered(&self) -> bool {
        usize::try_from(self.flow.answered()).unwrap_or(usize::MAX) >= self.entry
    }

    /// Counts the time up to `at`, pauses excluded (`0064` Q14).
    pub fn tick(&mut self, at: Duration) {
        let held = matches!(
            self.hold,
            Hold::Held { .. } | Hold::Tool | Hold::Change { reported: true, .. }
        );
        if !held {
            self.ran += at.saturating_sub(self.last);
        }
        self.last = at;
    }

    /// Milliseconds the job has run.
    #[must_use]
    pub fn elapsed_ms(&self) -> u64 {
        u64::try_from(self.ran.as_millis()).unwrap_or(u64::MAX)
    }

    /// Writes the next lines that fit beside `other` bytes of non-job lines; empty lines count
    /// as they come. Nothing goes out unless the job runs.
    pub fn fill(&mut self, other: usize, out: &mut Vec<u8>) {
        if self.hold != Hold::Running || self.addon_gate || self.addon_due.is_some() {
            return;
        }
        while let Some(line) = self.lines.get(self.next) {
            if self.system || self.changing {
                break;
            }
            let job_line = self.job_line(self.next);
            if self.next >= self.entry
                && let Some(marker) = self.markers.get(&job_line)
            {
                // The marker waits until every line before it is answered (`G4 P0` makes that
                // "executed"), then for its `set`; it is never sent.
                if self.flow.is_idle() {
                    self.addon_due = Some(marker.clone());
                }
                break;
            }
            if line.eq_ignore_ascii_case("M0") {
                // The connector holds here itself, so GRBL stays Idle and takes jogs (CN41).
                self.hold = Hold::Change {
                    reported: false,
                    moved: false,
                };
                break;
            }
            if line.is_empty() {
                self.flow.push(job_line, 0);
                self.next += 1;
                continue;
            }
            let bytes = line.len() + 1;
            let alone = is_system(line);
            let change = is_tool_change(line);
            if ((alone || change) && !self.flow.is_idle()) || !self.flow.fits(bytes, other) {
                break;
            }
            // One write per line, so no real-time byte lands inside it (addendum C4).
            out.extend_from_slice(line.as_bytes());
            out.push(b'\n');
            let distance = distance_word(line);
            self.sent_relative |= distance == Some(true);
            if let Some(set) = PinSet::of(line) {
                self.pin_flight.push_back((job_line, set));
                self.written_pins.push(set);
            }
            self.flow.push_line(job_line, bytes, distance);
            self.next += 1;
            if alone {
                self.system = true;
            }
            if change {
                self.changing = true;
            }
        }
    }

    /// After GRBL answered `$H` with `ok`: a pause deferred while it homed is requested now, without
    /// a drop limit, so `fill` sends nothing more; `true` means the caller writes `!` at once.
    pub fn send_deferred_hold(&mut self) -> bool {
        if self.hold != Hold::Deferred || self.homing() {
            return false;
        }
        self.hold = Hold::Requested(None);
        true
    }

    /// GRBL answered the oldest line: its job line, `None` when none was in flight.
    pub fn answer(&mut self) -> Option<u32> {
        let line = self.flow.answer();
        self.answered_pin = line
            .filter(|l| self.pin_flight.front().is_some_and(|(f, _)| f == l))
            .and_then(|_| self.pin_flight.pop_front().map(|(_, set)| set));
        if self.flow.is_idle() {
            self.system = false;
            self.changing = false;
        }
        line
    }

    /// The pin word the line answered last was, taken once.
    pub fn take_answered_pin(&mut self) -> Option<PinSet> {
        self.answered_pin.take()
    }

    /// The pin words written since the last call, oldest first.
    pub fn take_written_pins(&mut self) -> Vec<PinSet> {
        std::mem::take(&mut self.written_pins)
    }

    /// Whether a line with `G91` went out since the last call; clears the flag.
    pub fn take_sent_relative(&mut self) -> bool {
        std::mem::take(&mut self.sent_relative)
    }

    /// Whether the line GRBL answered last was a `G90` line and no `G91` line waits behind it:
    /// with an `ok`, GRBL stands in the absolute distance mode.
    #[must_use]
    pub fn answered_absolute(&self) -> bool {
        self.flow.last_distance() == Some(false) && !self.flow.relative_in_flight()
    }

    /// Whether a line with `G91` waits for its answer.
    #[must_use]
    pub fn relative_in_flight(&self) -> bool {
        self.flow.relative_in_flight()
    }

    /// Lines answered, counted in the job's text: a restart from line n starts at n - 1 and the
    /// entry lines count none.
    #[must_use]
    pub fn answered(&self) -> u32 {
        let lines = usize::try_from(self.flow.answered()).unwrap_or(usize::MAX);
        let past = u32::try_from(lines.saturating_sub(self.entry)).unwrap_or(u32::MAX);
        (self.first_line - 1).saturating_add(past)
    }

    /// Bytes in flight.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.flow.used()
    }

    /// Whether every line was written and answered.
    #[must_use]
    pub fn all_answered(&self) -> bool {
        self.next == self.lines.len() && self.flow.is_idle()
    }

    /// Whether every line was written, answered or not: a looped frame's lap end (ADR zc4t).
    #[must_use]
    pub fn all_written(&self) -> bool {
        self.next == self.lines.len()
    }

    /// Appends `lines` to the end of the stream, as the next lap of a looped frame; they go out
    /// with the next `fill`, behind what is in flight. The lines GRBL already answered are
    /// dropped first, so a long loop holds about two laps, never every lap it ran.
    pub fn append(&mut self, lines: Vec<String>) {
        let answered = usize::try_from(self.flow.answered()).unwrap_or(usize::MAX);
        let done = answered.saturating_sub(self.dropped).min(self.next);
        if self.entry == 0 && self.markers.is_empty() && done > 0 {
            self.lines.drain(..done);
            self.next -= done;
            self.dropped += done;
        }
        self.lines.extend(lines);
        self.finished_at_report = None;
    }

    /// How many lines the stream holds now (a looped frame drops its answered laps).
    #[must_use]
    pub fn held_lines(&self) -> usize {
        self.lines.len()
    }

    /// Whether every line was answered up to the end or up to a tool change's `M0`.
    #[must_use]
    pub fn drained(&self) -> bool {
        self.flow.is_idle() && (self.next == self.lines.len() || self.at_change())
    }

    /// Whether the stream holds at a tool change's `M0`, reported or not.
    #[must_use]
    pub fn at_change(&self) -> bool {
        matches!(self.hold, Hold::Change { .. })
    }

    /// Whether the hold at a tool change was reported: GRBL stands Idle for jogs, Zero and Home.
    #[must_use]
    pub fn change_reported(&self) -> bool {
        matches!(self.hold, Hold::Change { reported: true, .. })
    }

    /// grblHAL's Tool state began: the words of the `M6` line it holds ("Tool change: T2", empty
    /// when the line names no tool). The state is the one after the last it held, so the n-th
    /// hold is the n-th `M6` line of the prepared job.
    pub fn begin_tool_hold(&mut self) -> String {
        self.hold = Hold::Tool;
        let nth = self.tool_holds;
        self.tool_holds += 1;
        self.lines
            .iter()
            .filter(|line| is_m6(line))
            .nth(nth)
            .map(|line| tool_words(line))
            .unwrap_or_default()
    }

    /// The prepared lines before the held `M0`, for its change height.
    #[must_use]
    pub fn before_change(&self) -> &[String] {
        &self.lines[..self.next.min(self.lines.len())]
    }

    /// Resumes after a tool change's hold: the `M0` counts as answered without being sent, and
    /// lines go out again.
    pub fn pass_change(&mut self) {
        if !self.at_change() {
            return;
        }
        let job_line = self.job_line(self.next);
        self.flow.push(job_line, 0);
        self.next += 1;
        self.hold = Hold::Running;
    }

    /// Whether the line last written is a measuring line of `ranges` (inclusive job lines).
    #[must_use]
    pub fn in_measure(&self, ranges: &[(u32, u32)]) -> bool {
        let last = self.job_line(self.next.saturating_sub(1));
        self.next > self.entry && ranges.iter().any(|(a, b)| (*a..=*b).contains(&last))
    }

    /// Writes the measuring lines again from job line `first`, after every line written was
    /// answered: the counts go back with the stream. False when a line is still in flight.
    pub fn rewind(&mut self, first: u32) -> bool {
        let Some(back) = first
            .checked_sub(self.first_line)
            .and_then(|n| usize::try_from(n).ok())
        else {
            return false;
        };
        let index = self.entry + back;
        if !self.flow.is_idle() || index > self.next {
            return false;
        }
        self.flow
            .uncount(u32::try_from(self.next - index).unwrap_or(u32::MAX));
        self.next = index;
        self.system = false;
        self.changing = false;
        self.hold = Hold::Running;
        self.finished_at_report = None;
        true
    }

    /// Whether a tool change's line is in flight, the only line GRBL holds.
    #[must_use]
    pub fn change_in_flight(&self) -> bool {
        self.changing
    }

    /// Whether a `$` line (homing) is in flight.
    #[must_use]
    pub fn system_in_flight(&self) -> bool {
        self.system
    }

    /// Whether the line in flight is `$H`: a `$` line goes alone, so it is the last one written.
    #[must_use]
    pub fn homing(&self) -> bool {
        self.system
            && self
                .next
                .checked_sub(1)
                .and_then(|i| self.lines.get(i))
                .is_some_and(|l| l.to_ascii_uppercase().starts_with("$H"))
    }
}

#[cfg(test)]
mod tests;

/// Whether a prepared line (spaces removed, upper case) has an `M6` word, not `M60` or `M6.1`.
fn is_m6(line: &str) -> bool {
    line.match_indices("M6").any(|(at, _)| {
        !line[at + 2..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() || c == '.')
    })
}

/// "Tool change: T2" for the `T2` of an `M6` line, empty without one.
fn tool_words(line: &str) -> String {
    let digits: String = line
        .split_once('T')
        .map(|(_, rest)| rest.chars().take_while(char::is_ascii_digit).collect())
        .unwrap_or_default();
    if digits.is_empty() {
        String::new()
    } else {
        format!("Tool change: T{digits}")
    }
}
