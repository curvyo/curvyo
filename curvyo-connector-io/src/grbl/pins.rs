//! The pin words GRBL (grblHAL) is given: what a job's lines and a hand switch set, the off words
//! at a job's end and the answer of a pin written by hand (`specs/bkdk` S2b-C8, S2b-C10, S2b-C13).

use curvyo_connector_core::{Event, pin_word_kind};

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::stream::Stream;
use crate::grbl::texts;

/// The sentence of a pin word that waits for lines the controller still owes an answer for.
pub const BUSY: &str = "The controller is still taking the job's lines";

/// One output word: the pin, whether it is the analog word (`E`, `Q`) and the percent it sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinSet {
    /// The controller's pin number.
    pub pin: u32,
    /// `M67` and `M68` (the pin is an analog output).
    pub analog: bool,
    /// 0 to 100.
    pub value: u8,
}

impl PinSet {
    /// The pin word of `line`, `None` for any other line.
    #[must_use]
    pub fn of(line: &str) -> Option<Self> {
        let (pin, value, analog) = pin_word_kind(line)?;
        Some(Self { pin, analog, value })
    }

    /// The immediate word that switches the pin off: `M65 P<n>` or `M68 E<n> Q0`.
    #[must_use]
    pub fn off_line(self) -> String {
        if self.analog {
            format!("M68 E{} Q0", self.pin)
        } else {
            format!("M65 P{}", self.pin)
        }
    }
}

/// What the connector knows of the pins it set, and what it owes them.
#[derive(Debug, Default)]
pub struct Pins {
    /// The value each pin holds after the controller answered `ok` to a word.
    values: Vec<(u32, u8)>,
    /// The last word written to each pin since the last job end, answered or not.
    written: Vec<PinSet>,
    /// The off words of a job's end are out.
    pub(super) ending: bool,
    /// The first off word the controller refused since the job ended: the cause.
    failure: Option<String>,
    /// A job ended in an alarm with a pin on: it is switched off once the controller is `Idle`
    /// again after `$X` (S2b-C8).
    pub(super) after_alarm: bool,
}

impl Pins {
    /// A word was written: the pin is owed its off word when it was left above 0.
    pub fn wrote(&mut self, set: PinSet) {
        match self.written.iter_mut().find(|w| w.pin == set.pin) {
            Some(w) => *w = set,
            None => self.written.push(set),
        }
    }

    /// The controller answered `ok` to a word: the pin holds its value.
    pub fn acked(&mut self, set: PinSet) {
        match self.values.iter_mut().find(|(p, _)| *p == set.pin) {
            Some(v) => v.1 = set.value,
            None => self.values.push((set.pin, set.value)),
        }
    }

    /// What the pins hold as far as known, by pin number.
    #[must_use]
    pub fn values(&self) -> Vec<(u32, u8)> {
        let mut values = self.values.clone();
        values.sort_unstable();
        values
    }

    /// A reset or a lost link: nothing is known of the pins any more.
    pub fn forget_values(&mut self) {
        self.values.clear();
    }

    /// The pins left above 0.
    fn lit(&self) -> Vec<PinSet> {
        self.written
            .iter()
            .copied()
            .filter(|w| w.value > 0)
            .collect()
    }

    fn off_answered(&mut self, set: PinSet, error: Option<String>) {
        match error {
            None => {
                self.acked(PinSet { value: 0, ..set });
                self.written.retain(|w| w.pin != set.pin);
            }
            Some(text) => {
                self.values.retain(|(p, _)| *p != set.pin);
                // still owed its off word at the next job's end
                self.wrote(PinSet { value: 100, ..set });
                self.failure.get_or_insert(text);
            }
        }
    }

    /// The cause of an off word the controller refused, taken once.
    pub fn take_failure(&mut self) -> Option<String> {
        self.failure.take()
    }
}

/// A job that is held back by the end of its pins: the events it ends with, and its time.
#[derive(Debug)]
pub struct PinEnd {
    /// The events the end of the job gives once the off words are answered.
    pub events: Vec<Event>,
    /// The job's running time in milliseconds.
    pub elapsed_ms: u64,
}

impl GrblController {
    /// A pin word of a hand switch (`ControllerCommand::SetPin`): written at once while the
    /// controller holds none of the job's lines, else refused as busy (S2b-C10, S2b-C11).
    pub(super) fn set_pin(&mut self, line: &str) {
        let Some(set) = PinSet::of(line) else {
            self.events.push(Event::PinAnswered {
                pin: 0,
                error: Some(format!("{line}: not a pin word")),
                busy: false,
            });
            return;
        };
        let refuse = |text: &str, busy| Event::PinAnswered {
            pin: set.pin,
            error: Some(text.to_owned()),
            busy,
        };
        if self.alarmed {
            self.events
                .push(refuse("The controller is in alarm", false));
        } else if !self.pin_free() {
            self.events.push(refuse(BUSY, true));
        } else {
            self.write_pin_word(line, set, true);
        }
    }

    /// Nothing the controller was sent waits for its answer, and nothing else uses the link.
    fn pin_free(&self) -> bool {
        self.owed.is_empty()
            && self.stop.is_none()
            && self.jog.is_none()
            && self.pulse.is_none()
            && self.probe.is_none()
            && self.stream.as_ref().is_none_or(|s| s.in_flight() == 0)
    }

    fn write_pin_word(&mut self, line: &str, set: PinSet, hand: bool) {
        self.out.extend_from_slice(line.as_bytes());
        self.out.push(b'\n');
        self.pin_track.wrote(set);
        self.owed.push_back(Owed::Pin {
            bytes: line.len() + 1,
            set,
            hand,
        });
    }

    /// The `ok` or `error` of a pin word the connector wrote outside the job's stream.
    pub(super) fn on_pin_answer(&mut self, set: PinSet, hand: bool, code: Option<u16>) {
        let error = code.map(texts::error_text);
        if hand {
            if error.is_none() {
                self.pin_track.acked(set);
            }
            self.events.push(Event::PinAnswered {
                pin: set.pin,
                error,
                busy: false,
            });
            return;
        }
        if let Some(text) = &error {
            self.notices.push(format!("Pin {} off: {text}", set.pin));
        }
        self.pin_track.off_answered(set, error);
        if !self.pin_owed() {
            self.release_pin_end();
        }
    }

    /// An `ok` of a job line that was a pin word: the pin holds its value.
    pub(super) fn on_job_pin(&mut self, set: Option<PinSet>, code: Option<u16>) {
        if let (Some(set), None) = (set, code) {
            self.pin_track.acked(set);
        }
    }

    /// The pin words the running stream just wrote are owed their off word.
    pub(super) fn note_pins(&mut self) {
        let written = self
            .stream
            .as_mut()
            .map(Stream::take_written_pins)
            .unwrap_or_default();
        for set in written {
            self.pin_track.wrote(set);
        }
    }

    /// The same for a stream that is not the running one yet.
    pub(super) fn pins_written(&mut self, stream: &mut Stream) {
        for set in stream.take_written_pins() {
            self.pin_track.wrote(set);
        }
    }

    fn pin_owed(&self) -> bool {
        self.owed
            .iter()
            .any(|o| matches!(o, Owed::Pin { hand: false, .. }))
    }

    /// Writes the off word of every pin left above 0; false when there is none.
    fn write_pin_offs(&mut self) -> bool {
        let lit = self.pin_track.lit();
        for set in &lit {
            self.write_pin_word(&set.off_line(), PinSet { value: 0, ..*set }, false);
        }
        !lit.is_empty()
    }

    /// The job has answered every line and GRBL stands `Idle`: the pins it left on are switched
    /// off before the job counts as done. True once nothing is owed (S2b-C8).
    pub(super) fn pins_cleared(&mut self, reports: u64) -> bool {
        if self.pin_track.ending {
            return !self.pin_owed();
        }
        if !self.write_pin_offs() {
            return true;
        }
        self.pin_track.ending = true;
        if let Some(stream) = self.stream.as_mut() {
            stream.finished_at_report = Some(reports);
        }
        false
    }

    /// The job ended by a stop or a failure: `events` follow once the pins are off. In an alarm,
    /// or with no pin left on, they follow at once.
    pub(super) fn end_with_pins(&mut self, events: Vec<Event>, elapsed_ms: u64) {
        if self.deferred_alarm || self.alarmed {
            self.owe_pins_after_alarm();
            self.events.extend(events);
            return;
        }
        if !self.write_pin_offs() {
            self.events.extend(events);
            return;
        }
        self.pin_end = Some(PinEnd { events, elapsed_ms });
    }

    /// No off word goes out in an alarm: a pin the job left on is owed it at the next `Idle`.
    pub(super) fn owe_pins_after_alarm(&mut self) {
        if !self.pin_track.lit().is_empty() {
            self.pin_track.after_alarm = true;
        }
    }

    /// The controller stands `Idle` after an alarm was unlocked and takes lines: the pins the
    /// job left on are switched off (S2b-C8).
    pub(super) fn pins_off_after_alarm(&mut self, state: &str) {
        if !self.pin_track.after_alarm
            || state != "Idle"
            || self.alarmed
            || self.stream.is_some()
            || self.pin_end.is_some()
            || !self.pin_free()
        {
            return;
        }
        self.pin_track.after_alarm = false;
        self.write_pin_offs();
    }

    /// The off words are answered, or something ended the wait: the job's events go out, a
    /// refused off word turning a stop into a failure with its cause (S2b-C8).
    pub(super) fn release_pin_end(&mut self) {
        let Some(end) = self.pin_end.take() else {
            return;
        };
        let cause = self.pin_track.take_failure();
        for event in end.events {
            self.events.push(match (event, &cause) {
                (Event::Stopped, Some(cause)) => Event::JobFailedWith {
                    elapsed_ms: end.elapsed_ms,
                    detail: cause.clone(),
                },
                (Event::JobFailedWith { elapsed_ms, detail }, Some(cause)) => {
                    Event::JobFailedWith {
                        elapsed_ms,
                        detail: format!("{detail}; {cause}"),
                    }
                }
                (event, _) => event,
            });
        }
    }
}
