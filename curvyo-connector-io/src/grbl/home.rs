//! The `$H` the Home command writes, from the write to its answer (`specs/0118` M4).

use curvyo_connector_core::Event;

use crate::grbl::controller::GrblController;
use crate::grbl::texts;

/// The Home command's line: GRBL's homing cycle.
const HOME_LINE: &[u8] = b"$H\n";

/// A line outside a job's stream whose answer GRBL owes, oldest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owed {
    /// `M5`, `M9` or another line whose answer changes nothing, with its bytes.
    Line(usize),
    /// An unlock's `$X`: its `ok` lets GRBL take lines again.
    Unlock,
    /// The `G90` that ends the note of a relative distance mode (`grbl/distance.rs`).
    Absolute,
    /// The Home command's `$H`.
    Home,
    /// A jog's `$J=` line, with its bytes.
    Jog(usize),
    /// A line of the go to point's pulse block, with its bytes; `last` for its `M5 S0`.
    Pulse {
        /// The bytes of the line.
        bytes: usize,
        /// The block's last line.
        last: bool,
    },
    /// The line of a probing leg (`G91 G38.2 ...`) or the `G90` after its contact, with its bytes.
    Probe {
        /// The bytes of the line.
        bytes: usize,
        /// The `G90` after the contact.
        g90: bool,
    },
    /// A restart's `$$`, which reads `$32` again before the entry (`specs/0118` 38).
    Settings,
    /// A settings write's `$<n>=<v>` line, with its bytes (ADR fv64).
    SettingLine(usize),
    /// The guide's `$#` read, whose `[TLO:]` is reported to the job machine.
    Offsets,
    /// A line of a points operation (`$#`, `$G` or the point line), with its bytes.
    Points(usize),
    /// A pin word written outside the job's stream: a hand switch (`hand`) or an off word of
    /// a job's end (`specs/bkdk` S2b-C8, S2b-C10).
    Pin {
        /// The bytes of the line.
        bytes: usize,
        /// The word's pin and value.
        set: crate::grbl::pins::PinSet,
        /// A hand switch, not an off word.
        hand: bool,
    },
}

impl Owed {
    /// The bytes the line takes in GRBL's receive buffer.
    #[must_use]
    pub fn bytes(self) -> usize {
        match self {
            Self::Line(bytes)
            | Self::Jog(bytes)
            | Self::Pulse { bytes, .. }
            | Self::Probe { bytes, .. }
            | Self::SettingLine(bytes)
            | Self::Points(bytes)
            | Self::Pin { bytes, .. } => bytes,
            Self::Home => HOME_LINE.len(),
            Self::Absolute => crate::grbl::distance::G90.len(),
            Self::Offsets | Self::Unlock => 3,
            Self::Settings => crate::grbl::restart::SETTINGS_LINE.len(),
        }
    }
}

impl GrblController {
    /// Writes `$H` once, alone, never while a job streams or a stop runs (G14: only on the
    /// command). No `$X` first: GRBL 1.1 takes `$H` in Idle and in Alarm.
    pub(super) fn home(&mut self) {
        if self.write.is_some() {
            // The job machine already entered Homing: it ends as a failed homing, not stuck.
            self.events.push(Event::HomingFailed {
                detail: texts::WRITE_IN_FLIGHT.to_owned(),
            });
            return;
        }
        if self.stream_owns_link() || self.stop.is_some() || self.home_in_flight() {
            return;
        }
        self.note_moved();
        self.out.extend_from_slice(HOME_LINE);
        self.owed.push_back(Owed::Home);
        self.home_alarmed = false;
    }

    /// Whether the Home command's `$H` waits for its answer.
    pub(super) fn home_in_flight(&self) -> bool {
        self.owed.contains(&Owed::Home)
    }

    /// GRBL's answer to the Home command's `$H`: `ok` ends the homing and the alarm lock with it,
    /// `error:<n>` leaves GRBL where it was; the `ok` GRBL 1.1f sends after a homing alarm is
    /// consumed without `Homed`.
    pub(super) fn on_home_answer(&mut self, code: Option<u16>) {
        if self.word.as_deref() == Some("Home") {
            // The cycle is over: its word must not outlast it until the next report.
            self.word = None;
            self.events.push(Event::ControllerWord(None));
        }
        if std::mem::take(&mut self.home_alarmed) {
            return;
        }
        match code {
            None => {
                // GRBL answers `ok` once it stands Idle and homed: the last report's word is
                // older than that and must not refuse the next points or settings write.
                "Idle".clone_into(&mut self.state);
                self.alarmed = false;
                self.alarm_code = None;
                self.locked = false;
                self.home_pending = true;
                self.events.push(Event::Homed);
                self.restore_absolute();
            }
            Some(code) => self.events.push(Event::HomingFailed {
                detail: texts::error_text(code),
            }),
        }
    }
}
