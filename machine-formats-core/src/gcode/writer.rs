//! The writer of the move lines: what is written so far and what the controller holds.

use super::canonical::Coolant;
use super::{DwellUnit, Extra, Rules, WorkPoint, number, text};
use crate::units::Rpm;

/// `value` as a whole number: half away from zero, never negative.
pub(super) fn whole(value: f64) -> String {
    // invariant: dwells are small non-negative numbers of seconds
    #[allow(clippy::cast_possible_truncation)]
    let n = value.round().max(0.0) as i64;
    n.to_string()
}

/// The text written so far and what the controller holds: the last X, Y and Z and feed written
/// in micrometres (`None`: unknown, as after a probe or a canned cycle).
pub(super) struct Writer {
    pub(super) out: String,
    pub(super) at: [Option<i64>; 3],
    pub(super) feed: Option<i64>,
    pub(super) rules: Rules,
    /// Where the lines come from: from line index `.0` on, the origin `.1`.
    owners: Vec<(usize, u32)>,
    /// How far `out` was scanned for line ends and how many it held.
    scanned: (usize, usize),
}

impl Writer {
    pub(super) const fn new(rules: Rules) -> Self {
        Self {
            out: String::new(),
            at: [None; 3],
            feed: None,
            rules,
            owners: Vec::new(),
            scanned: (0, 0),
        }
    }

    fn line_count(&mut self) -> usize {
        let (from, count) = self.scanned;
        let count = count + self.out[from..].matches('\n').count();
        self.scanned = (self.out.len(), count);
        count
    }

    /// The lines written from now on come from `origin` (0: the writer's own).
    pub(super) fn own(&mut self, origin: u32) {
        let lines = self.line_count();
        match self.owners.last_mut() {
            Some(last) if last.0 == lines => last.1 = origin,
            _ => self.owners.push((lines, origin)),
        }
    }

    /// The origin of each line written.
    pub(super) fn line_origins(&mut self) -> Vec<u32> {
        let total = self.line_count();
        let mut out = vec![0; total];
        for (k, &(from, origin)) in self.owners.iter().enumerate() {
            let to = self.owners.get(k + 1).map_or(total, |next| next.0);
            out[from..to].fill(origin);
        }
        out
    }

    pub(super) fn line(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push('\n');
    }

    /// Appends ` <letter><value>`.
    pub(super) fn word(&mut self, letter: char, um: i64) {
        self.out.push(' ');
        self.out.push(letter);
        text::push_micrometres(&mut self.out, um);
    }

    /// Appends the feed word when `feed` differs from the one the controller holds.
    pub(super) fn feed_word(&mut self, feed: Option<f64>) {
        if let Some(f) = feed.map(text::micrometres)
            && Some(f) != self.feed
        {
            self.feed = Some(f);
            self.word('F', f);
        }
    }

    /// A `G0` or `G1` to `to` with only the changed axes, and the feed when it changed; nothing
    /// when no axis changes.
    pub(super) fn motion(&mut self, rapid: bool, to: [Option<f64>; 3], feed: Option<f64>) {
        let start = self.out.len();
        self.out.push_str(if rapid { "G0" } else { "G1" });
        let mut moved = false;
        for (i, axis) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            if let Some(v) = to[i].map(text::micrometres)
                && Some(v) != self.at[i]
            {
                self.word(axis, v);
                self.at[i] = Some(v);
                moved = true;
            }
        }
        if moved {
            self.feed_word(feed);
            self.out.push('\n');
        } else {
            self.out.truncate(start);
        }
    }

    /// A `G2` or `G3` to `to` around `centre` (criterion 88): X and Y always, I and J from the
    /// written start to the centre.
    pub(super) fn arc(
        &mut self,
        to: WorkPoint,
        centre: WorkPoint,
        clockwise: bool,
        feed: Option<f64>,
    ) {
        let um = text::micrometres;
        let start = [self.at[0].unwrap_or(0), self.at[1].unwrap_or(0)];
        #[allow(clippy::cast_precision_loss)] // exact: micrometres far below 2^53
        let mm = |v: i64| v as f64 / 1000.0;
        let end = [um(to.x()), um(to.y())];
        let offset = [um(centre.x() - mm(start[0])), um(centre.y() - mm(start[1]))];
        self.out.push_str(if clockwise { "G2" } else { "G3" });
        self.word('X', end[0]);
        self.word('Y', end[1]);
        self.word('I', offset[0]);
        self.word('J', offset[1]);
        let z = um(to.z());
        if Some(z) != self.at[2] {
            self.word('Z', z);
            self.at[2] = Some(z);
        }
        self.feed_word(feed);
        self.out.push('\n');
        self.at[0] = Some(end[0]);
        self.at[1] = Some(end[1]);
    }

    /// The word of `extra`; `running` is the speed the spindle runs at, `None` when it is off.
    pub(super) fn extra(&mut self, extra: &Extra, running: &mut Option<Rpm>) {
        match extra {
            Extra::Dwell(seconds) => self.dwell(*seconds),
            Extra::Pause => self.line(self.rules.pause()),
            Extra::SpindleOff => {
                self.line("M5");
                *running = None;
            }
            Extra::SpindleOn { reverse, rpm } => {
                let word = if *reverse { "M4" } else { "M3" };
                self.line(&format!("{word} S{}", rpm.get()));
                *running = Some(*rpm);
            }
            Extra::Coolant(Coolant::Mist) => self.line("M7"),
            Extra::Coolant(Coolant::Flood) => self.line("M8"),
            Extra::Coolant(Coolant::Off) => self.line("M9"),
            Extra::Switch(switch) => {
                for line in switch.lines() {
                    self.line(&line);
                }
            }
        }
    }

    /// `G4` for `seconds` in the dialect's unit.
    pub(super) fn dwell(&mut self, seconds: f64) {
        let line = match self.rules.dwell {
            DwellUnit::Seconds => format!("G4 P{}", number(seconds)),
            DwellUnit::SecondsWithPoint => {
                let p = number(seconds);
                let point = if p.contains('.') { "" } else { ".0" };
                format!("G4 P{p}{point}")
            }
            DwellUnit::Milliseconds => format!("G4 P{}", whole(seconds * 1000.0)),
            DwellUnit::SecondsWord => format!("G4 S{}", whole(seconds.ceil())),
        };
        self.line(&line);
    }
}
