//! The hub's hook outputs (`specs/bkdk` S2-C10 to S2-C12): a job's end calls and the safe value
//! set after them, the calls of a hand switch, and what the connector last set each add-on to.

use std::collections::VecDeque;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use curvyo_connector_core::addon::{
    EndResult, HandNow, HandSwitch, HookEvent, hand_switch, hook_safe_values, pin_values,
};
use curvyo_connector_core::{
    ControllerCommand, ErrorCode, Event, JobResult, LogLevel, Message, Peer, Role, State,
};

use super::{CONNECTOR, Hub, Inner, Refused};
use crate::admin_log::AdminEvent;
use crate::grbl::pins::BUSY;
use crate::hooks::{Reply, Request};

/// How a `SetOutput` is answered: at once, or by the controller later (a pin word).
#[derive(Debug)]
pub enum OutputStart {
    /// The answers to give now: none, or a refusal.
    Done(Vec<Message>),
    /// A pin word went out; an error, if any, comes on this channel, the `ok` as `Addons.pins`.
    Wait(Receiver<Message>),
}

/// The output part of the add-on state.
#[derive(Debug, Default)]
pub(super) struct OutputState {
    /// The calls of safe values and hand switches, run when the job's own calls are done.
    queue: VecDeque<Request>,
    /// The call in flight is one of `queue`'s, not the job's.
    pub(super) own_in_flight: bool,
    /// What the connector last set each add-on to.
    values: Vec<(String, u8)>,
    /// The add-ons a hand switch called `start` on since their last `end`: they are owed an `end`
    /// and their safe value at an alarm or a lost link.
    pub(super) started: Vec<String>,
    /// The add-ons the connector started to set their safe value since their last `end`: a hand
    /// switch needs no `start` for them and they are owed nothing.
    pub(super) parked: Vec<String>,
    /// The state the last turn saw, to find an alarm or a lost link.
    last: Option<State>,
    /// The connection that waits for the controller's answer to a pin word it asked for.
    pin_waiter: Option<Sender<Message>>,
}

impl OutputState {
    /// Queues a call to run after the ones already queued.
    pub(super) fn push_call(&mut self, request: Request) {
        self.queue.push_back(request);
    }

    /// Drops the calls not yet made (a failed restore leaves none behind).
    pub(super) fn clear_calls(&mut self) {
        self.queue.clear();
    }

    /// Whether a hand switch's or a safe value's call is queued or in flight.
    pub(super) fn busy(&self) -> bool {
        !self.queue.is_empty() || self.own_in_flight
    }

    /// What the connector last set the add-on to; none when unknown.
    pub(super) fn value_of(&self, id: &str) -> Option<u8> {
        self.values.iter().find(|(k, _)| k == id).map(|(_, v)| *v)
    }

    /// Notes a call that succeeded; true when the value shown changed. An `end` leaves a hook off.
    pub(super) fn record(&mut self, id: &str, event: HookEvent) -> bool {
        let value = match event {
            HookEvent::Set(value) => value,
            HookEvent::End(_) => {
                self.started.retain(|s| s != id);
                self.parked.retain(|s| s != id);
                0
            }
            HookEvent::Start => return false,
        };
        match self.values.iter_mut().find(|(k, _)| k == id) {
            Some((_, v)) if *v == value => false,
            Some((_, v)) => {
                *v = value;
                true
            }
            None => {
                self.values.push((id.to_owned(), value));
                true
            }
        }
    }
}

/// The job result a hook's `end` gets for the state the job ended in.
fn end_result(state: State) -> EndResult {
    match state {
        State::Done {
            result: JobResult::Completed,
        } => EndResult::Done,
        State::Done {
            result: JobResult::Stopped,
        } => EndResult::Stopped,
        _ => EndResult::Failed,
    }
}

impl Hub {
    /// The job ended: every configured add-on gets `end` with its result, also a skipped one.
    pub(super) fn job_ended(inner: &mut Inner, ended: State) {
        let result = end_result(ended);
        let state = &mut inner.addons;
        state.job_active = false;
        state.skipped = false;
        state.paused = None;
        state.resume_by = None;
        state.serving = None;
        state.queue.clear();
        state.held.clear();
        let ids: Vec<String> = state.running_ids();
        for id in ids {
            state
                .queue
                .extend(state.request(&id, HookEvent::End(result)));
        }
        Self::job_end_safe(inner);
    }

    /// The machine goes: no switch that still waits is made, and every add-on gets its `end`.
    pub(super) fn drop_output_calls(inner: &mut Inner) {
        let outputs = &mut inner.addons.outputs;
        outputs.queue.clear();
        outputs.started.clear();
        outputs.parked.clear();
    }

    /// The calls that set each safe value above 0 after an `end`, for every usable add-on: `start`
    /// first, so a `set` never follows an `end` without it (the hook contract, ADR 57jb decision
    /// 5). The add-on counts as parked from then on.
    pub(super) fn safe_calls(inner: &mut Inner) -> Vec<Request> {
        Self::safe_calls_except(inner, &[])
    }

    /// `safe_calls` without the add-ons in `held`.
    fn safe_calls_except(inner: &mut Inner, held: &[String]) -> Vec<Request> {
        let usable = inner.addons.running_ids();
        let mut calls = Vec::new();
        for (id, level) in hook_safe_values(inner.machine.machine_config()) {
            if !usable.contains(&id) || held.contains(&id) {
                continue;
            }
            let Some(set) = inner.addons.request(&id, HookEvent::Set(level)) else {
                continue;
            };
            let parked = &mut inner.addons.outputs.parked;
            if !parked.contains(&id) {
                parked.push(id.clone());
                calls.extend(inner.addons.request(&id, HookEvent::Start));
            }
            calls.push(set);
        }
        calls
    }

    /// A config was stored while the connector runs (S2-C10, once at its own start): the safe value
    /// of every add-on that is neither started nor parked is set, so a config stored first needs
    /// no restart. Nothing while a job runs; its end sets the values.
    pub(in crate::hub) fn config_stored(inner: &mut Inner) {
        if inner.addons.job_active {
            return;
        }
        let outputs = &inner.addons.outputs;
        let held: Vec<String> = [outputs.started.as_slice(), outputs.parked.as_slice()].concat();
        let mut calls = Self::parked_follow_config(inner);
        calls.extend(Self::safe_calls_except(inner, &held));
        inner.addons.outputs.queue.extend(calls);
    }

    /// The parked add-ons follow the stored config: a safe value above 0 that differs from what
    /// was set is set again, an add-on whose safe value is 0 or whose hook row is gone gets its
    /// `end` (S2-C12; `record` unparks it).
    fn parked_follow_config(inner: &mut Inner) -> Vec<Request> {
        let safe = hook_safe_values(inner.machine.machine_config());
        let parked = inner.addons.outputs.parked.clone();
        let mut calls = Vec::new();
        for id in parked {
            let level = safe.iter().find(|(k, _)| *k == id).map(|(_, v)| *v);
            let event = match level {
                Some(level) if inner.addons.outputs.value_of(&id) == Some(level) => continue,
                // a parked add-on switched by hand (also in `started`) keeps its hand value
                Some(_) if inner.addons.outputs.started.contains(&id) => continue,
                Some(level) => HookEvent::Set(level),
                None => HookEvent::End(EndResult::Stopped),
            };
            calls.extend(inner.addons.request(&id, event));
        }
        calls
    }

    /// A job ended and its `end` calls are queued: each safe value follows, after them.
    pub(super) fn job_end_safe(inner: &mut Inner) {
        inner.addons.outputs.started.clear();
        inner.addons.outputs.parked.clear();
        let calls = Self::safe_calls(inner);
        inner.addons.outputs.queue = calls.into();
    }

    /// An alarm or a lost link owes a hand-switched add-on `end` and its safe value.
    pub(super) fn outputs_watch(inner: &mut Inner) {
        let state = inner.machine.state();
        let last = inner.addons.outputs.last.replace(state);
        let alarmed = matches!(state, State::Alarm | State::NoController);
        if last == Some(state)
            || !alarmed
            || inner.addons.job_active
            || inner.addons.outputs.started.is_empty()
        {
            return;
        }
        let owed = std::mem::take(&mut inner.addons.outputs.started);
        inner.addons.outputs.parked.retain(|p| !owed.contains(p));
        let mut calls: Vec<Request> = owed
            .iter()
            .filter_map(|id| inner.addons.request(id, HookEvent::End(EndResult::Failed)))
            .collect();
        let safe = Self::safe_calls(inner);
        calls.extend(safe);
        inner.addons.outputs.queue.extend(calls);
    }

    /// Makes the next queued call of safe values or hand switches; true when one was submitted.
    pub(super) fn outputs_next(inner: &mut Inner) -> bool {
        // a held job takes the owner's hand switches and the restore of a Resume (S2b-C11)
        let held = inner.machine.state() == State::Paused
            && inner.addons.serving.is_none()
            && inner.addons.paused.is_none();
        if inner.addons.job_active && !held {
            return false;
        }
        let Some(request) = inner.addons.outputs.queue.pop_front() else {
            return false;
        };
        Self::submit(inner, request);
        inner.addons.outputs.own_in_flight = true;
        true
    }

    /// The output of a hook call as a log notice, for either kind of call.
    pub(super) fn note_output(inner: &mut Inner, reply: &Reply) {
        if !reply.outcome.output.is_empty() {
            let _ = inner.notices.send_at(
                LogLevel::Info,
                format!(
                    "Hook {}: {}",
                    reply.request.addon.hook,
                    reply.outcome.output.trim_end()
                ),
            );
        }
    }

    /// The answer of a safe-value or hand-switch call: a failure is a log line and the add-on's
    /// cause, never a pause or a blocked job end.
    pub(super) fn own_reply(&self, inner: &mut Inner, reply: &Reply) {
        let id = reply.request.addon.id.clone();
        let event = reply.request.event;
        let entry = inner.addons.entries.iter_mut().find(|e| e.config.id == id);
        match &reply.outcome.result {
            Ok(()) => {
                if let Some(entry) = entry {
                    entry.failure = None;
                }
                let _ = inner.addons.outputs.record(&id, event);
                // every successful call is answered, also one that leaves the value as it was
                inner.addons.push();
            }
            Err(cause) => {
                let cause = cause.text();
                if let Some(entry) = entry {
                    entry.failure = Some(cause.clone());
                }
                if event == HookEvent::Start {
                    let outputs = &mut inner.addons.outputs;
                    outputs.started.retain(|s| *s != id);
                    outputs.parked.retain(|s| *s != id);
                    outputs.queue.retain(|r| r.addon.id != id);
                }
                let detail = format!("{} {cause}", event.name());
                let log = AdminEvent::HookFailed {
                    id: id.clone(),
                    detail,
                };
                self.common.append_admin(CONNECTOR, &log);
                let _ = inner.notices.send(format!("Hook {id} failed: {cause}"));
                inner.addons.push();
                if inner.addons.held.restoring {
                    // a call of the Resume's restore: the job stays held with this cause (S2b-C12)
                    self.restore_failed(inner, &id, &cause);
                }
            }
        }
    }

    /// `SetOutput` from `peer` (S2-C12, S2b-C10): a refusal is answered at once, a hook's answer
    /// is the `Addons` push once its `set` ran, and a pin's is the controller's `ok` (the `Addons`
    /// push with its value) or its cause as an `Error`, which comes on the channel returned.
    pub fn set_output(&self, output: u16, value: u8, peer: &Peer, now: Instant) -> OutputStart {
        let mut inner = self.lock();
        self.turn(&mut inner, &[], now);
        self.switch_output(&mut inner, output, value, peer, now)
    }

    /// `SetOutput` (S2-C12, Frage 4bxh): the owner switches a hook output by hand outside a job;
    /// the answer is the `Addons` push once the add-on's `set` ran, `start` first when it had none
    /// since its last `end`. A pin is written to the controller (S2b-C10).
    pub(in crate::hub) fn switch_output(
        &self,
        inner: &mut Inner,
        output: u16,
        value: u8,
        peer: &Peer,
        now: Instant,
    ) -> OutputStart {
        // foreground mode has no roles (the access table's own rule)
        if self.role_of(peer).is_some_and(|role| role != Role::Owner) {
            return OutputStart::Done(vec![Refused::fixed(ErrorCode::OwnerRequired).message()]);
        }
        let Message::Addons { addons, .. } = inner.addons.message() else {
            return OutputStart::Done(Vec::new());
        };
        let state = inner.machine.state();
        let held = state == State::Paused;
        let addons_now = &inner.addons;
        // the connector speaks to a hook one call at a time; in a hold a Resume's restore counts
        let call_busy = held
            && (addons_now.in_flight.is_some()
                || addons_now.serving.is_some()
                || addons_now.paused.is_some()
                || !addons_now.queue.is_empty()
                || addons_now.outputs.busy()
                || addons_now.resume_by.is_some());
        let now_state = HandNow {
            state: &state,
            call_busy,
            held_mode: inner.machine.held_job().and_then(|j| j.mode),
        };
        let switch = hand_switch(
            inner.machine.machine_config(),
            &addons,
            output,
            value,
            &now_state,
        );
        match switch {
            Err(refusal) => Self::refused(refusal.code, refusal.message),
            Ok(HandSwitch::Pin { line, .. }) => {
                if held {
                    Self::note_job_value(inner, output);
                }
                Self::write_pin(self, inner, &line, now)
            }
            Ok(HandSwitch::Hook { addon, value }) => {
                Self::switch_hook(inner, &addons, (output, addon, value), held)
            }
        }
    }

    /// An answer that refuses a hand switch.
    fn refused(code: ErrorCode, text: String) -> OutputStart {
        OutputStart::Done(vec![Refused { code, text }.message()])
    }

    /// A hand switch of a hook output: its `set` is queued, after a `start` outside a hold; in a
    /// hold the job's own `start` ran and the job's value is noted (S2b-C12).
    fn switch_hook(
        inner: &mut Inner,
        addons: &[curvyo_connector_core::addon::AddonEntry],
        (output, addon, value): (u16, String, u8),
        held: bool,
    ) -> OutputStart {
        if held && (inner.addons.skipped || !inner.addons.job_active) {
            let text = "The job runs without its add-ons: switch the output when it has ended";
            return Self::refused(ErrorCode::Busy, text.to_owned());
        }
        let Some(set) = inner.addons.request(&addon, HookEvent::Set(value)) else {
            let cause = addons.iter().find(|a| a.id == addon);
            let cause = cause.and_then(|a| a.cause.clone()).unwrap_or_default();
            let text = format!("output {output}: add-on {addon} is not available ({cause})");
            return Self::refused(ErrorCode::InvalidConfig, text);
        };
        if held {
            Self::note_job_value(inner, output);
            inner.addons.outputs.push_call(set);
            return OutputStart::Done(Vec::new());
        }
        let mut calls = Vec::new();
        let outputs = &mut inner.addons.outputs;
        if !outputs.started.contains(&addon) {
            let parked = outputs.parked.contains(&addon);
            outputs.started.push(addon.clone());
            if !parked {
                calls.extend(inner.addons.request(&addon, HookEvent::Start));
            }
        }
        calls.push(set);
        inner.addons.outputs.queue.extend(calls);
        OutputStart::Done(Vec::new())
    }

    /// Writes a hand switch's pin word to the controller; its answer is the controller's.
    fn write_pin(&self, inner: &mut Inner, line: &str, now: Instant) -> OutputStart {
        let refuse = |code, text: &str| {
            OutputStart::Done(vec![
                Refused {
                    code,
                    text: text.to_owned(),
                }
                .message(),
            ])
        };
        if inner.addons.outputs.pin_waiter.is_some() {
            return refuse(ErrorCode::Busy, BUSY);
        }
        let at = self.at(now);
        let Some(controller) = inner.controller.as_mut() else {
            return refuse(ErrorCode::WrongState, "No controller is connected");
        };
        let (sender, receiver) = channel();
        inner.addons.outputs.pin_waiter = Some(sender);
        let events = controller.command(
            &ControllerCommand::SetPin {
                line: line.to_owned(),
            },
            None,
            at,
        );
        for event in events {
            self.apply(inner, event, now, &mut Vec::new());
        }
        OutputStart::Wait(receiver)
    }

    /// The controller answered a hand switch's pin word: `ok` is the `Addons` push with the
    /// pin's value, an `error` the cause for the connection that asked (S2b-C10). Nothing is
    /// invented for a pin the connector did not set.
    pub(in crate::hub) fn finish_pin(&self, inner: &mut Inner, event: Event) {
        let Event::PinAnswered { pin, error, busy } = event else {
            return;
        };
        if inner.addons.held.pin_pending().is_some() {
            self.restore_pin_answered(inner, error);
            return;
        }
        let waiter = inner.addons.outputs.pin_waiter.take();
        let Some(text) = error else {
            Self::sync_pins(inner);
            return;
        };
        let _ = inner
            .notices
            .send(format!("Pin {pin} not switched: {text}"));
        let code = if busy {
            ErrorCode::Busy
        } else {
            ErrorCode::NotForController
        };
        if let Some(waiter) = waiter {
            let _ = waiter.send(Refused { code, text }.message());
        }
    }

    /// The pins the controller holds, as the outputs of the config that name them: `Addons.pins`
    /// is pushed when they changed (S2b-C13). None after the controller was lost.
    pub(in crate::hub) fn sync_pins(inner: &mut Inner) {
        if inner.controller.is_none() {
            // a lost controller answers nothing more
            inner.addons.outputs.pin_waiter = None;
        }
        let known = inner
            .controller
            .as_ref()
            .map(|c| c.pins())
            .unwrap_or_default();
        let pins = pin_values(inner.machine.machine_config(), &known);
        if pins != inner.addons.pins {
            inner.addons.pins = pins;
            inner.addons.push();
        }
    }
}
