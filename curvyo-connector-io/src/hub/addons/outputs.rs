//! The hub's hook outputs (`specs/bkdk` S2-C10 to S2-C12): a job's end calls and the safe value
//! set after them, the calls of a hand switch, and what the connector last set each add-on to.

use std::collections::VecDeque;

use curvyo_connector_core::addon::{
    EndResult, HookEvent, hand_switch, hook_safe_values, job_blocks_hand_switch,
};
use curvyo_connector_core::{ErrorCode, JobResult, LogLevel, Message, Peer, Role, State};

use super::{CONNECTOR, Hub, Inner, Refused};
use crate::admin_log::AdminEvent;
use crate::hooks::{Reply, Request};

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
}

impl OutputState {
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
        let ids: Vec<String> = state.running_ids();
        for id in ids {
            state
                .queue
                .extend(state.request(&id, HookEvent::End(result)));
        }
        Self::job_end_safe(inner);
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
        if inner.addons.job_active {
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
                self.append_admin(inner, CONNECTOR, &log);
                let _ = inner.notices.send(format!("Hook {id} failed: {cause}"));
                inner.addons.push();
            }
        }
    }

    /// `SetOutput` (S2-C12, Frage 4bxh): the owner switches a hook output by hand outside a job;
    /// the answer is the `Addons` push once the add-on's `set` ran, `start` first when it had none
    /// since its last `end`.
    pub(in crate::hub) fn set_output(
        inner: &mut Inner,
        output: u16,
        value: u8,
        peer: &Peer,
    ) -> Vec<Message> {
        // foreground mode has no roles (the access table's own rule)
        if Self::role_of(inner, peer).is_some_and(|role| role != Role::Owner) {
            return vec![Refused::fixed(ErrorCode::OwnerRequired).message()];
        }
        let Message::Addons { addons, .. } = inner.addons.message() else {
            return Vec::new();
        };
        let busy = job_blocks_hand_switch(&inner.machine.state()) || inner.addons.job_active;
        let switch = hand_switch(inner.machine.machine_config(), &addons, output, value, busy);
        let refuse = |code, text: String| vec![Refused { code, text }.message()];
        let switch = match switch {
            Ok(switch) => switch,
            Err(refusal) => return refuse(refusal.code, refusal.message),
        };
        let Some(set) = inner
            .addons
            .request(&switch.addon, HookEvent::Set(switch.value))
        else {
            let cause = addons.iter().find(|a| a.id == switch.addon);
            let cause = cause.and_then(|a| a.cause.clone()).unwrap_or_default();
            let text = format!(
                "output {output}: add-on {} is not available ({cause})",
                switch.addon
            );
            return refuse(ErrorCode::InvalidConfig, text);
        };
        let mut calls = Vec::new();
        let outputs = &mut inner.addons.outputs;
        if !outputs.started.contains(&switch.addon) {
            let parked = outputs.parked.contains(&switch.addon);
            outputs.started.push(switch.addon.clone());
            if !parked {
                calls.extend(inner.addons.request(&switch.addon, HookEvent::Start));
            }
        }
        calls.push(set);
        inner.addons.outputs.queue.extend(calls);
        Vec::new()
    }
}
