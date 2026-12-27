//! The hub's add-on hooks (ADR gy9m R4 to R8; criteria 43, 46, 49 to 55): which add-ons can run,
//! the calls the stream waits for, the pause after a failed call and its resume, the `end`
//! events, and the `Addons` answers and pushes. No call is ever waited for under the hub's lock.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use curvyo_connector_core::addon::{
    AddonConfig, AddonEntry, AddonFailure, EndResult, FailureAction, HookEvent, PinValue,
    environment, on_failure, values_before,
};
use curvyo_connector_core::{ErrorCode, Message, Peer, Role, State};

use super::{Hub, Inner, Refused};
use crate::admin_log::AdminEvent;
use crate::grbl::stream::AddonWait;
use crate::hooks::{HookFolders, Reply, Request, Runner, Unusable, call, sha256_hex};

mod held;
pub(super) mod outputs;

/// The host's own name in the logs.
const CONNECTOR: &str = "connector";

/// One configured add-on as the hub knows it.
#[derive(Debug)]
struct Entry {
    config: AddonConfig,
    /// The hook's checked path, or why it cannot run.
    path: Result<PathBuf, Unusable>,
    /// The cause of the last failed call, cleared by the next success.
    failure: Option<String>,
}

/// The add-on part of the hub's state.
#[derive(Debug, Default)]
pub(crate) struct AddonState {
    /// Where hooks are read from; `None` until the server set hooks up (no hook runs).
    pub(super) folders: Option<HookFolders>,
    runner: Option<Runner>,
    entries: Vec<Entry>,
    /// The calls still to make for what the stream waits for, in order.
    queue: VecDeque<Request>,
    in_flight: Option<Receiver<Reply>>,
    /// The stream's wait the queue serves.
    serving: Option<AddonWait>,
    /// The running job's `start` ran; its `end` is owed.
    job_active: bool,
    /// An owner resumed without the add-ons: the rest of the job runs no `start` or `set`.
    skipped: bool,
    /// The job paused for this failed call; Resume retries it.
    paused: Option<(AddonFailure, Request)>,
    /// A Resume waits for the retry of the failed call.
    resume_by: Option<Peer>,
    /// The line a restart starts from: each add-on's last value before it is set first.
    pub(super) restart_from: Option<u32>,
    /// The last `end` call failed (criterion 54).
    end_failed: Option<AddonFailure>,
    /// The ids last told to the controller.
    told: Vec<String>,
    subscribers: Vec<Sender<Message>>,
    /// The pins the controller holds as far as known, as outputs (`Addons.pins`, S2b-C13).
    pins: Vec<PinValue>,
    /// Safe values, hand switches and the values shown (`specs/bkdk` S2-C10 to S2-C12).
    outputs: outputs::OutputState,
    /// The outputs switched by hand while the job is held and their restore at Resume (S2b-C12).
    held: held::HeldState,
}

impl AddonState {
    /// The add-ons the stream holds for: usable and not skipped.
    fn running_ids(&self) -> Vec<String> {
        if self.skipped {
            return Vec::new();
        }
        self.entries
            .iter()
            .filter(|e| e.path.is_ok())
            .map(|e| e.config.id.clone())
            .collect()
    }

    /// `Addons` as it stands.
    fn message(&self) -> Message {
        Message::Addons {
            addons: self
                .entries
                .iter()
                .map(|e| AddonEntry {
                    id: e.config.id.clone(),
                    kind: e.config.kind.clone(),
                    flow: e.config.flow,
                    usable: e.path.is_ok() && e.failure.is_none(),
                    cause: match &e.path {
                        Err(unusable) => Some(unusable.cause().to_owned()),
                        Ok(_) => e.failure.clone(),
                    },
                    value: self.outputs.value_of(&e.config.id),
                })
                .collect(),
            end_failed: self.end_failed.clone(),
            pins: self.pins.clone(),
        }
    }

    fn push(&mut self) {
        let message = self.message();
        self.subscribers.retain(|s| s.send(message.clone()).is_ok());
    }

    pub(super) fn request(&self, id: &str, event: HookEvent) -> Option<Request> {
        let entry = self.entries.iter().find(|e| e.config.id == id)?;
        let path = entry.path.clone().ok()?;
        // A switch takes 0 or 100 only (ADR 57jb decision 4): mapped once here, so the env, the
        // recorded value, the config comparison and the wire agree.
        let event = match event {
            HookEvent::Set(value) if !entry.config.flow => {
                HookEvent::Set(if value > 0 { 100 } else { 0 })
            }
            other => other,
        };
        Some(Request {
            addon: entry.config.clone(),
            path,
            event,
        })
    }

    /// The pause cause `Status` carries while the job waits for a Resume.
    pub(super) fn pause_cause(&self) -> Option<AddonFailure> {
        let paused = self.paused.as_ref().map(|(failure, _)| failure.clone());
        paused.or_else(|| self.held.failure())
    }
}

impl Hub {
    /// Sets hooks up (`--hooks-dir` or the default folders) with calls killed after `limit`, and
    /// reads the configured add-ons.
    pub fn set_hooks(&self, folders: HookFolders, limit: Duration) {
        let mut inner = self.lock();
        inner.addons.folders = Some(folders);
        inner.addons.runner = Some(Runner::new(limit));
        Self::read_addons(&mut inner);
    }

    /// At the connector's start, before connections: one `admin.log` line per configured hook
    /// (name, path, SHA-256, or why it cannot run), then `end stopped` to every usable add-on, a
    /// pump left on by a crash is turned off (criteria 54, 55). Blocks up to `limit` per add-on.
    pub fn start_hooks(&self, limit: Duration) {
        let calls: Vec<Request> = {
            let mut inner = self.lock();
            for entry in &inner.addons.entries {
                self.log_hook(&inner, CONNECTOR, entry);
            }
            let ids: Vec<String> = inner.addons.running_ids();
            let ends = ids
                .iter()
                .filter_map(|id| inner.addons.request(id, HookEvent::End(EndResult::Stopped)));
            let mut calls: Vec<Request> = ends.collect();
            calls.extend(Self::safe_calls(&mut inner));
            calls
        };
        for request in calls {
            let env = environment(request.event, &request.addon);
            let outcome = call(&request.path, &env, limit);
            if let Err(cause) = outcome.result {
                let mut inner = self.lock();
                let detail = format!("{} {}", request.event.name(), cause.text());
                let id = request.addon.id.clone();
                if request.event == HookEvent::Start {
                    // a failed start leaves the add-on unstarted: a hand switch starts it again
                    inner.addons.outputs.parked.retain(|s| *s != id);
                }
                self.append_admin(&inner, CONNECTOR, &AdminEvent::HookFailed { id, detail });
            }
        }
    }

    /// One `admin.log` line for `entry`'s hook: name, path and SHA-256, or why it cannot run.
    fn log_hook(&self, inner: &Inner, by: &str, entry: &Entry) {
        let hook = &entry.config.hook;
        let detail = match &entry.path {
            Ok(path) => match sha256_hex(path) {
                Ok(sha256) => format!("{hook} {} sha256={sha256}", path.display()),
                Err(e) => format!("{hook} {} sha256 unreadable: {e}", path.display()),
            },
            Err(unusable) => format!("{hook} {}", unusable.cause()),
        };
        let id = entry.config.id.clone();
        self.append_admin(inner, by, &AdminEvent::Hook { id, detail });
    }

    /// After an accepted configuration: reads the add-ons again and writes the `admin.log` hook
    /// line of every add-on added or changed by it (R7).
    pub(super) fn read_addons_logged(&self, inner: &mut Inner, by: &str) {
        let before: Vec<AddonConfig> = inner
            .addons
            .entries
            .iter()
            .map(|e| e.config.clone())
            .collect();
        Self::read_addons(inner);
        for entry in &inner.addons.entries {
            if !before.contains(&entry.config) {
                self.log_hook(inner, by, entry);
            }
        }
    }

    /// Reads the configured add-ons again and checks their hooks (at start, after an accepted
    /// configuration, before each job's `start`).
    pub(super) fn read_addons(inner: &mut Inner) {
        let configs = match &inner.mode {
            super::HubMode::Configured(config) => config.addons.clone(),
            _ => Vec::new(),
        };
        Self::tell_machine_addons(inner);
        let state = &mut inner.addons;
        let Some(folders) = &state.folders else {
            state.entries.clear();
            // no hook runs: every add-on is as good as missing for a job's hook outputs
            let missing = configs
                .iter()
                .map(|c| (c.id.clone(), "missing".to_owned()))
                .collect();
            inner.machine.set_unavailable(missing);
            return;
        };
        let entries: Vec<Entry> = configs
            .into_iter()
            .map(|config| {
                let failure = state
                    .entries
                    .iter()
                    .find(|e| e.config == config)
                    .and_then(|e| e.failure.clone());
                Entry {
                    path: folders.resolve(&config.hook),
                    config,
                    failure,
                }
            })
            .collect();
        let changed = entries.len() != state.entries.len()
            || entries
                .iter()
                .zip(&state.entries)
                .any(|(a, b)| a.config != b.config || a.path != b.path);
        state.entries = entries;
        // what a job's hook outputs are checked against: the hook's path, not a failed call
        let unavailable = state
            .entries
            .iter()
            .filter_map(|e| {
                Some((
                    e.config.id.clone(),
                    e.path.as_ref().err()?.cause().to_owned(),
                ))
            })
            .collect();
        inner.machine.set_unavailable(unavailable);
        if changed {
            state.push();
        }
    }

    /// The hooks an `ApplyConfig` names, checked in the hook folders: an unknown or unsafe hook
    /// is refused naming its field (ADR gy9m R1).
    pub(super) fn check_hooks(inner: &Inner, addons: &[AddonConfig]) -> Result<(), Refused> {
        let system = HookFolders::system();
        let folders = inner.addons.folders.as_ref().unwrap_or(&system);
        for (index, addon) in addons.iter().enumerate() {
            if let Err(unusable) = folders.resolve(&addon.hook) {
                return Err(Refused {
                    code: ErrorCode::InvalidConfig,
                    text: format!(
                        "addons[{index}].hook: {} is not installed or not safe ({})",
                        addon.hook,
                        unusable.cause()
                    ),
                });
            }
        }
        Ok(())
    }

    /// `Addons` and the receiver of every change after (`GetAddons`).
    pub fn subscribe_addons(&self) -> (Message, Receiver<Message>) {
        let mut inner = self.lock();
        let (sender, receiver) = channel();
        inner.addons.subscribers.push(sender);
        (inner.addons.message(), receiver)
    }

    /// A `Resume` while the job waits for an add-on: a member's `skip_addons` is refused, an
    /// owner's skips every add-on for the rest of the job; a plain Resume retries the failed call
    /// and resumes once it succeeded. `None` lets the Resume through to the job machine.
    pub(super) fn addon_resume(
        &self,
        inner: &mut Inner,
        skip: bool,
        peer: &Peer,
    ) -> Option<Vec<Message>> {
        if skip && peer.role != Role::Owner {
            return Some(vec![Refused::fixed(ErrorCode::OwnerRequired).message()]);
        }
        if skip && (inner.addons.paused.is_some() || inner.addons.job_active) {
            inner.addons.skipped = true;
            inner.addons.paused = None;
            // the owner chose the rest of the job without add-ons: no hook is set back, a pin is
            Self::keep_pin_notes(inner);
            inner.addons.resume_by = None;
            inner.addons.queue.clear();
            for id in inner.addons.running_ids_all() {
                self.append_admin(inner, &peer.name, &AdminEvent::AddonSkipped { id });
            }
            Self::tell_ids(inner);
            if inner.addons.serving.take().is_some()
                && let Some(controller) = inner.controller.as_mut()
            {
                controller.addon_passed();
            }
            if inner.machine.state() == State::Paused && inner.addons.held.has_notes() {
                inner.addons.resume_by = Some(peer.clone());
                return Some(vec![inner.machine.status()]);
            }
            return None;
        }
        inner.addons.held.retry();
        if inner.addons.resume_by.is_some() {
            // a Resume is on its way: the job goes on once the add-ons are done
            return Some(vec![inner.machine.status()]);
        }
        if let Some((_, request)) = inner.addons.paused.take() {
            inner.addons.queue.push_front(request);
            inner.addons.resume_by = Some(peer.clone());
            return Some(vec![inner.machine.status()]);
        }
        if inner.machine.state() == State::Paused && inner.addons.held.has_notes() {
            // outputs switched by hand are set back to the job's value before the job goes on
            inner.addons.resume_by = Some(peer.clone());
            return Some(vec![inner.machine.status()]);
        }
        None
    }

    /// Tells the controller which add-ons the stream holds for.
    fn tell_ids(inner: &mut Inner) {
        let ids = inner.addons.running_ids();
        if let Some(controller) = inner.controller.as_mut() {
            controller.set_addons(ids.clone());
        }
        inner.addons.told = ids;
    }

    /// The add-on work of one turn: a finished call, a job that ended, the next call.
    pub(super) fn addons_turn(&self, inner: &mut Inner, now: Instant) {
        Self::sync_pins(inner);
        let restoring = inner.addons.resume_by.is_some() || inner.addons.held.busy();
        if inner.addons.entries.is_empty() && inner.addons.told.is_empty() && !restoring {
            return;
        }
        if inner.addons.running_ids() != inner.addons.told || inner.addons.serving.is_none() {
            Self::tell_ids(inner);
        }
        if let Some(reply) = inner
            .addons
            .in_flight
            .as_ref()
            .and_then(|r| r.try_recv().ok())
        {
            inner.addons.in_flight = None;
            Self::note_output(inner, &reply);
            if std::mem::take(&mut inner.addons.outputs.own_in_flight) {
                self.own_reply(inner, &reply);
            } else {
                self.on_reply(inner, reply, now);
            }
        }
        let state = inner.machine.state();
        if inner.addons.job_active && !matches!(state, State::Running | State::Paused) {
            Self::job_ended(inner, state);
        }
        Self::outputs_watch(inner);
        if inner.addons.in_flight.is_some() {
            return;
        }
        if inner.addons.paused.is_none()
            && let Some(request) = inner.addons.queue.pop_front()
        {
            Self::submit(inner, request);
            return;
        }
        if inner.addons.paused.is_some()
            || !inner.addons.queue.is_empty()
            || Self::outputs_next(inner)
        {
            return;
        }
        if inner.addons.serving.is_none() && self.held_resume(inner, now) {
            return;
        }
        if inner.addons.serving.take().is_some() {
            if let Some(controller) = inner.controller.as_mut() {
                controller.addon_passed();
            }
            if let Some(peer) = inner.addons.resume_by.take() {
                let resume = Message::Resume { skip_addons: false };
                self.apply(
                    inner,
                    curvyo_connector_core::Event::Message(resume, peer),
                    now,
                    &mut Vec::new(),
                );
            }
            return;
        }
        let wait = inner.controller.as_ref().and_then(|c| c.addon_wait());
        if let Some(wait) = wait {
            Self::serve(inner, wait);
        }
    }

    /// Queues the calls the stream's `wait` needs.
    fn serve(inner: &mut Inner, wait: AddonWait) {
        if wait == AddonWait::Gate {
            // A hook installed or changed since is found without a restart (R2).
            Self::read_addons(inner);
        }
        let state = &mut inner.addons;
        match &wait {
            AddonWait::Gate => {
                state.job_active = true;
                state.end_failed = None;
                for id in state.running_ids() {
                    // an add-on already started (a safe value, a hand switch) since its last
                    // `end` gets no second `start`: `start` and `end` stay paired (gy9m)
                    let outputs = &state.outputs;
                    if outputs.parked.contains(&id) || outputs.started.contains(&id) {
                        continue;
                    }
                    state.queue.extend(state.request(&id, HookEvent::Start));
                }
                if let Some(line) = state.restart_from.take() {
                    let text = inner.machine.held_job().map(|j| j.text.clone());
                    let values = text.map(|t| values_before(&t, line)).unwrap_or_default();
                    for (id, value) in values {
                        state
                            .queue
                            .extend(state.request(&id, HookEvent::Set(value)));
                    }
                }
            }
            AddonWait::Set(id, value) => {
                state
                    .queue
                    .extend(state.request(id, HookEvent::Set(*value)));
            }
        }
        state.serving = Some(wait);
    }

    fn submit(inner: &mut Inner, request: Request) {
        let Some(runner) = &inner.addons.runner else {
            return;
        };
        inner.addons.in_flight = Some(runner.submit(request));
    }

    fn on_reply(&self, inner: &mut Inner, reply: Reply, now: Instant) {
        let id = reply.request.addon.id.clone();
        let event = reply.request.event;
        let entry = inner.addons.entries.iter_mut().find(|e| e.config.id == id);
        let cause = match reply.outcome.result {
            Ok(()) => {
                let changed = entry.is_some_and(|e| e.failure.take().is_some());
                let shown = inner.addons.outputs.record(&id, event);
                let ended = matches!(event, HookEvent::End(_));
                let ended = ended && (inner.addons.end_failed.take().is_some() || shown);
                if changed || ended {
                    inner.addons.push();
                }
                return;
            }
            Err(cause) => cause.text(),
        };
        if let Some(entry) = entry {
            entry.failure = Some(cause.clone());
        }
        let detail = format!("{} {cause}", event.name());
        self.append_admin(
            inner,
            CONNECTOR,
            &AdminEvent::HookFailed {
                id: id.clone(),
                detail,
            },
        );
        let failure = AddonFailure { id, cause };
        match on_failure(!matches!(event, HookEvent::End(_))) {
            FailureAction::Notice => {
                let _ = inner
                    .notices
                    .send("Air pump hook failed at job end: check the pump".to_owned());
                inner.addons.end_failed = Some(failure);
            }
            FailureAction::Pause => {
                let _ = inner.notices.send(format!(
                    "Paused: {} hook failed ({})",
                    failure.id, failure.cause
                ));
                inner.addons.paused = Some((failure, reply.request));
                if inner.addons.resume_by.take().is_some() {
                    // The retry failed: the job stays paused, the status names the cause again.
                    let status = inner.machine.status();
                    self.route(inner, status, &mut Vec::new());
                } else {
                    let pause = curvyo_connector_core::Event::Message(Message::Pause, Peer::host());
                    self.apply(inner, pause, now, &mut Vec::new());
                }
            }
        }
        inner.addons.push();
    }
}

impl AddonState {
    /// Every configured add-on's id, for the skip's log lines.
    fn running_ids_all(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.config.id.clone()).collect()
    }
}
