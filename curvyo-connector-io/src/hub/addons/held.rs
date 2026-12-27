//! The outputs of a held job (`specs/bkdk` S2b-C11, S2b-C12): the job's value of each output the
//! owner switched by hand in the hold, and the Resume that sets those values back before the job
//! goes on.

use std::time::Instant;

use curvyo_connector_core::addon::{
    AddonFailure, HandNow, HandSwitch, HookEvent, hand_switch, hook_safe_values, pin_values,
};
use curvyo_connector_core::{ControllerCommand, Event, Message, State};

use super::super::{Hub, Inner};

/// The hold's notes and the progress of a Resume's restore.
#[derive(Debug, Default)]
pub(in crate::hub) struct HeldState {
    /// The job's value of each output switched by hand in this hold, by output number, noted at
    /// the first switch of the output (the hook's last value or its safe value; the pin's value
    /// the controller holds or 0).
    notes: Vec<(u16, u8)>,
    /// The restore's calls were queued; a failure of one of them is the cause of the hold.
    pub(in crate::hub) restoring: bool,
    /// Pin words of the restore not yet written.
    pins: std::collections::VecDeque<(u16, String)>,
    /// The output of the restore's pin word the controller has not answered.
    pin_pending: Option<u16>,
    /// Why the last restore failed; shown as the pause cause until the next Resume.
    failure: Option<AddonFailure>,
}

impl HeldState {
    /// The pause cause of a failed restore.
    pub(in crate::hub) fn failure(&self) -> Option<AddonFailure> {
        self.failure.clone()
    }

    /// Whether a hand switch noted a value this hold.
    pub(in crate::hub) fn has_notes(&self) -> bool {
        !self.notes.is_empty()
    }

    /// The output of the restore's pin word awaiting the controller's answer.
    pub(in crate::hub) fn pin_pending(&self) -> Option<u16> {
        self.pin_pending
    }

    /// Whether the restore has work or an answer to wait for.
    pub(in crate::hub) fn busy(&self) -> bool {
        !self.pins.is_empty() || self.pin_pending.is_some()
    }

    /// The new Resume starts clean: a failure of the last one no longer shows.
    pub(in crate::hub) fn retry(&mut self) {
        self.failure = None;
        self.restoring = false;
        self.pins.clear();
        self.pin_pending = None;
    }

    /// The job ended or the hold was left.
    pub(in crate::hub) fn clear(&mut self) {
        self.notes.clear();
        self.retry();
    }
}

impl Hub {
    /// The owner skipped the add-ons: the hook notes go, a pin is no add-on and is still set back
    /// to the job's value before the Resume reaches the job (S2b-C12).
    pub(in crate::hub) fn keep_pin_notes(inner: &mut Inner) {
        let known = inner
            .controller
            .as_ref()
            .map(|c| c.pins())
            .unwrap_or_default();
        let pins = pin_values(inner.machine.machine_config(), &known);
        let held = &mut inner.addons.held;
        held.notes
            .retain(|(o, _)| pins.iter().any(|p| p.output == *o));
        held.retry();
    }

    /// The value `output` holds now: a hook's last value or its safe value, a pin's value as the
    /// controller holds it or 0; `None` for an output the config does not name.
    fn output_value(inner: &Inner, output: u16) -> Option<u8> {
        let Message::Addons { addons, .. } = inner.addons.message() else {
            return None;
        };
        let state = State::Paused;
        let now = HandNow {
            state: &state,
            call_busy: false,
            held_mode: inner.machine.held_job().and_then(|j| j.mode),
        };
        let config = inner.machine.machine_config();
        match hand_switch(config, &addons, output, 0, &now).ok()? {
            HandSwitch::Hook { addon, .. } => {
                let safe = hook_safe_values(config);
                let safe = safe
                    .iter()
                    .find(|(id, _)| *id == addon)
                    .map_or(0, |(_, v)| *v);
                Some(inner.addons.outputs.value_of(&addon).unwrap_or(safe))
            }
            HandSwitch::Pin { .. } => {
                let known = inner
                    .controller
                    .as_ref()
                    .map(|c| c.pins())
                    .unwrap_or_default();
                let pins = pin_values(config, &known);
                Some(
                    pins.iter()
                        .find(|p| p.output == output)
                        .map_or(0, |p| p.value),
                )
            }
        }
    }

    /// Notes the job's value of `output` at its first hand switch in the hold.
    pub(in crate::hub) fn note_job_value(inner: &mut Inner, output: u16) {
        if inner.addons.held.notes.iter().any(|(o, _)| *o == output) {
            return;
        }
        if let Some(value) = Self::output_value(inner, output) {
            inner.addons.held.notes.push((output, value));
        }
    }

    /// Queues the calls that set each noted output back to the job's value where it differs;
    /// true when there was anything to do.
    fn queue_restore(&self, inner: &mut Inner) -> bool {
        let notes = inner.addons.held.notes.clone();
        let Message::Addons { addons, .. } = inner.addons.message() else {
            return false;
        };
        let held_mode = inner.machine.held_job().and_then(|j| j.mode);
        let mut any = false;
        for (output, job) in notes {
            if Self::output_value(inner, output) == Some(job) {
                continue;
            }
            let state = State::Paused;
            let now_state = HandNow {
                state: &state,
                call_busy: false,
                held_mode,
            };
            let switch = hand_switch(
                inner.machine.machine_config(),
                &addons,
                output,
                job,
                &now_state,
            );
            match switch {
                Ok(HandSwitch::Hook { addon, value }) => {
                    let Some(set) = inner.addons.request(&addon, HookEvent::Set(value)) else {
                        // the hook cannot be called: never a Resume with its hand value
                        self.restore_failed(inner, &addon, "The add-on is not available");
                        return true;
                    };
                    inner.addons.outputs.push_call(set);
                    any = true;
                }
                Ok(HandSwitch::Pin { output, line, .. }) => {
                    inner.addons.held.pins.push_back((output, line));
                    any = true;
                }
                Err(refusal) => {
                    self.restore_failed(inner, &format!("output {output}"), &refusal.message);
                    return true;
                }
            }
        }
        if any {
            inner.addons.held.restoring = true;
        }
        any
    }

    /// A Resume waits for the restore: one step of it per turn. Returns true while a Resume is
    /// pending (the caller's turn is then done); the Resume reaches the job machine only when
    /// every output is back at the job's value (S2b-C12).
    pub(in crate::hub) fn held_resume(&self, inner: &mut Inner, now: Instant) -> bool {
        if inner.addons.resume_by.is_none() {
            return false;
        }
        if inner.addons.held.pin_pending.is_some() {
            return true;
        }
        if let Some((output, line)) = inner.addons.held.pins.pop_front() {
            self.write_restore_pin(inner, output, &line, now);
            return true;
        }
        if !inner.addons.held.restoring && self.queue_restore(inner) {
            return true;
        }
        // nothing left to set back: the job goes on
        let Some(peer) = inner.addons.resume_by.take() else {
            return false;
        };
        inner.addons.held.clear();
        let resume = Message::Resume { skip_addons: false };
        self.apply(inner, Event::Message(resume, peer), now, &mut Vec::new());
        true
    }

    /// Writes one pin word of the restore; the controller's answer comes to `finish_pin`.
    fn write_restore_pin(&self, inner: &mut Inner, output: u16, line: &str, now: Instant) {
        let at = self.at(now);
        let Some(controller) = inner.controller.as_mut() else {
            let id = format!("output {output}");
            self.restore_failed(inner, &id, "No controller is connected");
            return;
        };
        inner.addons.held.pin_pending = Some(output);
        let command = ControllerCommand::SetPin {
            line: line.to_owned(),
        };
        for event in controller.command(&command, None, at) {
            self.apply(inner, event, now, &mut Vec::new());
        }
    }

    /// The controller answered a restore's pin word.
    pub(in crate::hub) fn restore_pin_answered(&self, inner: &mut Inner, error: Option<String>) {
        let Some(output) = inner.addons.held.pin_pending.take() else {
            return;
        };
        match error {
            None => Self::sync_pins(inner),
            Some(text) => self.restore_failed(inner, &format!("output {output}"), &text),
        }
    }

    /// A call of the restore failed: the job stays held with the cause, and the Resume that
    /// started the restore is over; the next Resume tries again.
    pub(in crate::hub) fn restore_failed(&self, inner: &mut Inner, id: &str, cause: &str) {
        let held = &mut inner.addons.held;
        held.restoring = false;
        held.pins.clear();
        held.pin_pending = None;
        held.failure = Some(AddonFailure {
            id: id.to_owned(),
            cause: cause.to_owned(),
        });
        inner.addons.resume_by = None;
        inner.addons.outputs.clear_calls();
        let _ = inner.notices.send(format!("Not set back: {id} ({cause})"));
        inner.addons.push();
        let status = inner.machine.status();
        self.route(inner, status, &mut Vec::new());
    }
}
