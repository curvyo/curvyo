//! The controller behind the job machine, as the hub drives it (`specs/0064-machine-connector/adrs.md`
//! C2): commands in, events, bytes for the port and terminal lines out. Pure: no port, clock or
//! thread; the caller passes the bytes read and the time since the server's start.

use std::time::Duration;

use curvyo_connector_core::{ControllerCommand, ControllerInfo, Event, Job};

/// What one turn of a controller produced.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Advance {
    /// Events for the job machine, in order.
    pub events: Vec<Event>,
    /// Bytes for the port, in order.
    pub write: Vec<u8>,
    /// Lines for the connector's terminal.
    pub notices: Vec<String>,
    /// The link is to be closed and opened again; the terminal line that says why.
    pub close: Option<String>,
    /// The stream is to be closed and opened again while the controller stays (a Duet's web
    /// connection that answered late or in no form Curvyo reads); the terminal line that says why.
    pub reopen: Option<String>,
}

/// The answer of a controller that writes no pin word (`ControllerCommand::SetPin`): every
/// controller but GRBL, which has its own in slice 2b step Q6.
#[must_use]
pub(crate) fn pin_refused(line: &str, controller: &str) -> Vec<Event> {
    vec![Event::PinAnswered {
        pin: curvyo_connector_core::pin_word(line).map_or(0, |(pin, _)| pin),
        error: Some(format!("{controller} writes no pin word")),
        busy: false,
    }]
}

/// A controller: the fake one or GRBL over serial.
pub trait Controller: Send {
    /// What it reports about itself; `None` until identified.
    fn info(&self) -> Option<ControllerInfo>;
    /// A command of the job machine (with the held job); events that follow at once. Bytes the
    /// command needs go out with the next [`Controller::advance`].
    fn command(
        &mut self,
        command: &ControllerCommand,
        job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event>;
    /// Bytes read from the link since the last call, and the time since the server's start.
    fn advance(&mut self, read: &[u8], at: Duration) -> Advance;
    /// The add-ons whose markers the next job's stream holds for (ADR gy9m R5); only a GRBL
    /// link sees markers, every other controller ignores them.
    fn set_addons(&mut self, _ids: Vec<String>) {}
    /// The point rows locked at the connector, handed over before a Zero XY or Zero Z so the
    /// write of the active system can be refused (ADR sznq decision 3); only GRBL has points.
    fn set_locked_points(&mut self, _keys: Vec<curvyo_connector_core::PointKey>) {}
    /// The link to the controller opened (`true`) or was lost (`false`); only the controllers
    /// whose settings stand without a link (`LinuxCNC`, Smoothieware, Duet) keep themselves across
    /// it. The events end what was in flight when the link was lost.
    fn link(&mut self, _up: bool) -> Vec<Event> {
        Vec::new()
    }
    /// The name of a controller that takes Stop and settings only (`LinuxCNC`, S10a-C9); every
    /// motion message is refused with `NotForController`.
    fn stop_only(&self) -> Option<&'static str> {
        None
    }
    /// Whether the controller runs jobs (`LinuxCNC` from slice 1 of `specs/bkdk`) although it is
    /// a file source: its job messages and Pause, Resume and Stop are not refused (S1-C27).
    fn takes_jobs(&self) -> bool {
        false
    }
    /// Whether the controller loops a frame (raises `LapWritten`, ADR zc4t decision 5): GRBL
    /// and the fake controller; its entry of `Machines` announces it.
    fn loops_frames(&self) -> bool {
        false
    }
    /// What a controller that reports nothing over a link says of itself when the hub attaches
    /// it: the fake controller's laser mode and `$30`, so frame power can be tested on it.
    fn attach_events(&self) -> Vec<Event> {
        Vec::new()
    }
    /// The words a job message is refused with (`NotForController`) while the controller takes
    /// jobs but cannot run one here (a `LinuxCNC` connector that is not on its host).
    fn job_refusal(&self) -> Option<&'static str> {
        None
    }
    /// Why a start is refused before a byte is sent, from what the controller last reported
    /// (a `LinuxCNC` that is off or in E-stop, S1-C42); `at` is the time since the server's start.
    fn start_refusal(&self, _at: Duration) -> Option<(curvyo_connector_core::ErrorCode, String)> {
        None
    }
    /// The Stop of a held job that never started, for a program somebody else may have started
    /// (S10a-C9): by default today's Stop; Smoothieware sends its console's `abort`, which keeps
    /// the position and does not halt an idle board (S3j-C4).
    fn abort_held(&mut self, at: Duration) {
        self.command(&ControllerCommand::Stop, None, at);
    }
    /// The board ended the stream of the link. True when nothing is lost by it (the Duet's web
    /// port closes after an answer, or after an idle time): the link opens again at once and
    /// says nothing; false: the link is lost as any failed stream is.
    fn board_closed(&mut self) -> bool {
        false
    }
    /// A pin the controller's host reports outside its own link (`halcmd getp`) is wanted now.
    fn wants_pin(&self) -> bool {
        false
    }
    /// What the pin said (`None`: no answer); events that follow (the tool-change wait).
    fn sample_pin(&mut self, _value: Option<bool>) -> Vec<Event> {
        Vec::new()
    }
    /// What the running stream waits for from the hooks.
    fn addon_wait(&self) -> Option<crate::grbl::stream::AddonWait> {
        None
    }
    /// The pins the connector set since the last job's end and the value (0 to 100) each holds,
    /// by the controller's own pin number (`specs/bkdk` S2b-C13); only GRBL tracks them.
    fn pins(&self) -> Vec<(u32, u8)> {
        Vec::new()
    }
    /// The awaited hook calls succeeded or were skipped: the stream goes on.
    fn addon_passed(&mut self) {}
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use curvyo_connector_core::{ControllerCommand, Event};

    use super::Controller;

    #[test]
    fn s2b_c10_a_controller_without_pin_words_refuses_a_pin_word_by_name() {
        let mut fake = crate::fake_controller::FakeController::new(100, None);
        let events = fake.command(
            &ControllerCommand::SetPin {
                line: "M64 P3".to_owned(),
            },
            None,
            Duration::ZERO,
        );
        assert_eq!(
            events,
            [Event::PinAnswered {
                pin: 3,
                error: Some("The fake controller writes no pin word".to_owned()),
                busy: false,
            }]
        );
        assert!(fake.pins().is_empty());
    }
}
