//! Holds a pulse or fire step back until a status report read after the request says `Idle`.

use std::time::Duration;

use curvyo_connector_core::{
    Event, FireRefusal, ProbeResult, PulseLength, PulsePower, STATUS_FRESH,
};

use crate::grbl::probe::ProbeAsk;

use crate::grbl::controller::GrblController;

/// What waits for the fresh report.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::grbl) enum Gated {
    /// A power test's fire step.
    Fire { s: u32, dwell_ms: u32 },
    /// One probing leg (`specs/3q0n` slice 16).
    Probe(ProbeAsk),
    /// The focus pulse.
    Pulse {
        power: PulsePower,
        length: PulseLength,
    },
}

/// A request that waits, the report that releases it and the time it gives up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::grbl) struct Gate {
    what: Gated,
    needs: u64,
    until: Duration,
}

impl GrblController {
    /// Asks for a report now and holds `what` until the one that answers it is read: a report
    /// read before the request may predate a hold (`!` at idle makes `Hold:0` on the next report).
    pub(super) fn gate(&mut self, what: Gated, at: Duration) {
        if self.fresh.is_some() {
            self.refuse(what, FireRefusal::NotIdle);
            return;
        }
        let in_flight = u64::from(self.last_poll.is_some_and(|poll| poll >= self.last_report));
        self.fresh = Some(Gate {
            what,
            needs: self.reports + in_flight + 1,
            until: at + STATUS_FRESH,
        });
        self.out.push(b'?');
        self.last_poll = Some(at);
    }

    /// The report just read releases the waiting request, if it is the one asked for.
    pub(super) fn fresh_report(&mut self, _at: Duration) {
        let Some(gate) = self.fresh.filter(|g| self.reports >= g.needs) else {
            return;
        };
        self.fresh = None;
        match gate.what {
            Gated::Fire { s, dwell_ms } => self.fire_now(s, dwell_ms),
            Gated::Pulse { power, length } => self.pulse_now(power, length),
            Gated::Probe(ask) => self.probe_now(ask),
        }
    }

    /// No such report came in time: nothing is written.
    pub(super) fn fresh_time(&mut self, at: Duration) {
        if let Some(gate) = self.fresh.filter(|g| at >= g.until) {
            self.fresh = None;
            self.refuse(gate.what, FireRefusal::NoRecentStatus);
        }
    }

    fn refuse(&mut self, what: Gated, why: FireRefusal) {
        self.events.push(match what {
            Gated::Fire { .. } => Event::FireRefused {
                detail: why.to_string(),
            },
            Gated::Pulse { .. } => Event::PulseSkipped,
            Gated::Probe(_) => Event::ProbeEnded(ProbeResult::Refused {
                detail: why.to_string(),
            }),
        });
    }
}

#[cfg(test)]
mod tests {
    use curvyo_connector_core::ControllerCommand;

    use crate::controller::Controller;

    use super::*;
    use crate::grbl::Timing;
    use crate::grbl::reply::Report;

    fn idle() -> GrblController {
        let mut c = GrblController::new("/dev/ttyUSB0", 115_200, Timing::default(), Duration::ZERO);
        c.identify = None;
        c.state = "Idle".to_owned();
        c.reports = 1;
        c.settings.set(32, "1");
        c.settings.set(30, "1000");
        c.out.clear();
        c
    }

    fn report(state: &str, sub: Option<u8>, accessories: &str, pins: &str) -> Report {
        Report {
            state: state.to_owned(),
            sub,
            accessories: accessories.to_owned(),
            pins: pins.to_owned(),
            ..Report::default()
        }
    }

    fn pulse() -> ControllerCommand {
        ControllerCommand::Pulse {
            power: PulsePower::new(50).unwrap(),
            length: PulseLength::new(300).unwrap(),
        }
    }

    fn fire() -> ControllerCommand {
        ControllerCommand::Fire {
            s: 100,
            dwell_ms: 300,
        }
    }

    /// Asks `command` on a controller that still believes `Idle`, then reads `report`: the bytes
    /// written and the events.
    fn ask(command: &ControllerCommand, report: &Report) -> (String, Vec<Event>) {
        let mut c = idle();
        let mut events = c.command(command, None, Duration::from_secs(5));
        assert_eq!(c.out, b"?", "only the request for a report goes out first");
        assert!(events.is_empty());
        c.out.clear();
        c.reports += 1;
        c.on_report(report, Duration::from_secs(5));
        events.append(&mut c.events);
        (String::from_utf8(c.out.clone()).unwrap(), events)
    }

    #[test]
    fn a_hold_after_the_last_report_stops_both_before_a_byte() {
        for command in [fire(), pulse()] {
            let (bytes, events) = ask(&command, &report("Hold", Some(0), "", ""));
            assert!(bytes.is_empty(), "{command:?}: {bytes:?}");
            assert!(
                matches!(
                    events.as_slice(),
                    [Event::FireRefused { .. } | Event::PulseSkipped]
                ),
                "{events:?}"
            );
        }
    }

    #[test]
    fn a_door_pin_or_a_laser_that_is_on_stops_both_before_a_byte() {
        for r in [
            report("Idle", None, "", "D"),
            report("Idle", None, "S", ""),
            report("Door", Some(0), "", ""),
        ] {
            for command in [fire(), pulse()] {
                let (bytes, _) = ask(&command, &r);
                assert!(bytes.is_empty(), "{command:?} {r:?}: {bytes:?}");
            }
        }
    }

    #[test]
    fn an_idle_report_releases_the_block() {
        for command in [fire(), pulse()] {
            let (bytes, events) = ask(&command, &report("Idle", None, "", ""));
            assert!(bytes.contains("M3") && bytes.contains("M5 S0"), "{bytes:?}");
            assert!(events.is_empty());
        }
    }

    #[test]
    fn no_report_in_time_writes_nothing() {
        let mut c = idle();
        c.command(&fire(), None, Duration::from_secs(5));
        c.out.clear();
        c.fresh_time(Duration::from_secs(5) + STATUS_FRESH);
        assert!(c.out.is_empty());
        assert!(matches!(c.events.as_slice(), [Event::FireRefused { .. }]));
    }

    #[test]
    fn a_changed_maximum_power_is_told_to_the_job_machine_again() {
        let mut c = idle();
        c.events.clear();
        let mut fresh = c.settings.clone();
        fresh.set(30, "255");
        c.take_settings(fresh.clone());
        assert!(
            c.events.iter().any(|e| matches!(
                e,
                Event::ControllerFacts(f) if f.s_max == Some(255)
            )),
            "{:?}",
            c.events
        );
        c.events.clear();
        c.take_settings(fresh);
        assert!(
            !c.events
                .iter()
                .any(|e| matches!(e, Event::ControllerFacts(_)))
        );
    }
}
