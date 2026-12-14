//! One probing leg for GRBL (`specs/3q0n` S16-C2 to C5, C11, ADR 658s decision 1): the leg waits
//! for a status report read after the request, is refused with nothing written when the probe pin
//! is closed or GRBL is not `Idle`, writes its `G91 G38.2` line alone, reads the contact from
//! `[PRB:x,y,z:1]`, and only after the contact's `ok` writes `G90`. Every failure (`ALARM:4`,
//! `ALARM:5`, an `error:`, a hold, a door, a reset, Stop) ends the leg and writes no further line;
//! the machine's own stop or the unlock is the maker's next move, and the `G91` it may leave is
//! noted so `G90` follows the unlock, a homing or before the next stream (`grbl/distance.rs`).

use std::time::Duration;

use curvyo_connector_core::{Event, JogAxis, Millimetres, ProbeResult, ProbeSign, probe_line};

use crate::grbl::controller::GrblController;
use crate::grbl::home::Owed;
use crate::grbl::texts;

/// The probing leg that is in GRBL's hands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProbeLeg {
    /// The contact GRBL printed, in machine coordinates.
    contact: Option<[f64; 3]>,
    /// The `G90` after the contact was written.
    g90: bool,
}

/// What a request for a leg carries, held back until the fresh report.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeAsk {
    /// The axis.
    pub axis: JogAxis,
    /// The direction.
    pub direction: ProbeSign,
    /// The travel in mm.
    pub travel: Millimetres,
    /// The feed in mm/min.
    pub feed: f64,
}

impl GrblController {
    fn probe_refused(&mut self, detail: String) {
        self.events
            .push(Event::ProbeEnded(ProbeResult::Refused { detail }));
    }

    /// `ControllerCommand::Probe`, once a report read after the request is in: nothing is written
    /// unless that report says `Idle` without a state word, the probe pin open and the door
    /// closed, and nothing else is in GRBL's hands; a closed probe ends the leg with `Closed`.
    pub(super) fn probe_now(&mut self, ask: ProbeAsk) {
        let busy = self.stream.is_some()
            || self.stop.is_some()
            || self.home_in_flight()
            || self.alarmed
            || self.jogging()
            || self.pulsing()
            || self.write.is_some()
            || self.points.is_some();
        if busy {
            return self.probe_refused("Not idle.".to_owned());
        }
        if self.pins.contains('D') {
            return self.probe_refused("The door is open.".to_owned());
        }
        if self.state != "Idle" {
            return self.probe_refused(format!("Controller state: {}.", self.state));
        }
        if self.pins.contains('P') {
            self.events.push(Event::ProbeEnded(ProbeResult::Closed));
            return;
        }
        let line = probe_line(ask.axis, ask.direction, ask.travel, ask.feed);
        if self.owed_bytes() + line.len() > self.rx_size {
            return self.probe_refused(texts::PATH_NO_ROOM.to_owned());
        }
        self.laser_off_first();
        self.note_moved();
        // `G91` stays in force after an alarm or an `error:` that ends the leg, until `G90`.
        self.note_distance(&line);
        self.out.extend_from_slice(line.as_bytes());
        self.owed.push_back(Owed::Probe {
            bytes: line.len(),
            g90: false,
        });
        self.probe = Some(ProbeLeg::default());
    }

    /// `[PRB:x,y,z:1]` of the leg's line; `:0` and the lines `$#` prints are not a contact.
    pub(super) fn on_probe_line(&mut self, text: &str) {
        let Some(leg) = self.probe.as_mut().filter(|l| !l.g90) else {
            return;
        };
        let Some(inner) = text.strip_prefix("[PRB:").and_then(|t| t.strip_suffix(']')) else {
            return;
        };
        if self.offsets_pending {
            return;
        }
        if let Some((axes, "1")) = inner.rsplit_once(':')
            && let Some(at) = parse_axes(axes)
        {
            leg.contact = Some(at.map(|v| self.settings.to_mm(v)));
        }
    }

    /// GRBL's answer to the leg's line or to the `G90` after it.
    pub(super) fn on_probe_answer(&mut self, code: Option<u16>, g90: bool) {
        let Some(leg) = self.probe.as_mut() else {
            // The leg ended already (an alarm): this is the late `ok` of GRBL's own order.
            return;
        };
        if let Some(code) = code {
            let text = texts::error_text(code);
            let result = if g90 {
                ProbeResult::Failed { detail: text }
            } else {
                ProbeResult::NoContact { text }
            };
            self.probe = None;
            self.events.push(Event::ProbeEnded(result));
            return;
        }
        if g90 {
            let Some(at) = leg.contact else {
                self.probe = None;
                self.events.push(Event::ProbeEnded(ProbeResult::Failed {
                    detail: "No contact was reported.".to_owned(),
                }));
                return;
            };
            self.probe = None;
            self.absolute_taken();
            self.events
                .push(Event::ProbeEnded(ProbeResult::Contact(at.map(Millimetres))));
            return;
        }
        if leg.contact.is_none() {
            self.probe = None;
            self.events.push(Event::ProbeEnded(ProbeResult::NoContact {
                text: "Probe did not touch.".to_owned(),
            }));
            return;
        }
        // The contact is read: the line is answered, so `G90` may follow (never in an alarm).
        leg.g90 = true;
        self.out.extend_from_slice(b"G90\n");
        self.owed.push_back(Owed::Probe {
            bytes: 4,
            g90: true,
        });
    }

    /// An alarm while a leg runs: `ALARM:4` and `ALARM:5` are the probe's own (no contact), any
    /// other alarm ends the leg too; nothing further is written.
    pub(super) fn probe_alarmed(&mut self, code: u16) {
        if self.probe.take().is_none() {
            return;
        }
        let text = texts::alarm_text(code);
        self.events.push(Event::ProbeEnded(match code {
            4 | 5 => ProbeResult::NoContact { text },
            _ => ProbeResult::Failed { detail: text },
        }));
    }

    /// A reset nobody here asked for while a leg ran: the leg is over.
    pub(super) fn probe_ended_by_reset(&mut self) {
        if self.probe.take().is_some() {
            self.events.push(Event::ProbeEnded(ProbeResult::Failed {
                detail: "The controller was reset.".to_owned(),
            }));
        }
    }

    /// An alarm that came as a report state, not as `ALARM:<n>`: the leg is over.
    pub(super) fn probe_ended_by_alarm(&mut self) {
        if self.probe.take().is_some() {
            self.events.push(Event::ProbeEnded(ProbeResult::Failed {
                detail: "Alarm.".to_owned(),
            }));
        }
    }

    /// A report while a leg runs: a hold or an open door ends it with the stop of G12, from its
    /// reset, since GRBL already holds.
    pub(super) fn probe_report(&mut self, state: &str, at: Duration) {
        let holds = state.starts_with("Hold") || state.starts_with("Door");
        if self.probe.is_some() && self.stop.is_none() && holds {
            self.events.push(Event::ProbeEnded(ProbeResult::Failed {
                detail: format!(
                    "Controller state: {}.",
                    state.split(':').next().unwrap_or(state)
                ),
            }));
            self.probe = None;
            self.start_stop((true, false, false), None, at);
        }
    }
}

/// `x,y,z` of a `[PRB:` line, in the controller's units.
fn parse_axes(text: &str) -> Option<[f64; 3]> {
    let mut parts = text.split(',').map(|p| p.trim().parse::<f64>().ok());
    let at = [parts.next()??, parts.next()??, parts.next()??];
    (parts.next().is_none() && at.iter().all(|v| v.is_finite())).then_some(at)
}
