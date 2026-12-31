//! The hooks of a machine's add-ons before any job: found, checked, logged at the start.

use std::time::Duration;

use curvyo_connector_core::ErrorCode;
use curvyo_connector_core::addon::{AddonConfig, EndResult, HookEvent, environment};

use super::{CONNECTOR, Entry};
use crate::admin_log::AdminEvent;
use crate::hooks::{HookFolders, Outcome, Request, Runner, call, sha256_hex};
use crate::hub::{Hub, Inner, Refused};

impl Hub {
    /// Sets hooks up (`--hooks-dir` or the default folders) with calls killed after `limit`, and
    /// reads the configured add-ons.
    pub fn set_hooks(&self, folders: HookFolders, limit: Duration) {
        let mut inner = self.lock();
        inner.addons.folders = Some(folders);
        inner.addons.runner = Some(Runner::new(limit, self.machine.id));
        Self::read_addons(&mut inner);
    }

    /// At the connector's start, before connections: one `admin.log` line per configured hook
    /// (name, path, SHA-256, or why it cannot run), then `end stopped` to every usable add-on, a
    /// pump left on by a crash is turned off (criteria 54, 55). Blocks up to `limit` per add-on.
    pub fn start_hooks(&self, limit: Duration) {
        let calls: Vec<Request> = {
            let mut inner = self.lock();
            for entry in &inner.addons.entries {
                self.log_hook(CONNECTOR, entry);
            }
            Self::stop_calls(&mut inner)
        };
        for request in calls {
            let env = environment(request.event, &request.addon, self.machine.id);
            let outcome = call(&request.path, &env, limit);
            self.log_failed_stop(&request, &outcome);
        }
    }

    /// The machine goes and its threads have ended: `end stopped` to every usable add-on, so one
    /// switched on by hand does not stay on, after the call that may still run; then its hooks
    /// are never called again. Blocks up to the limit per call.
    pub(in crate::hub) fn end_hooks(&self) {
        let replies: Vec<_> = {
            let mut inner = self.lock();
            inner.addons.queue.clear();
            Self::drop_output_calls(&mut inner);
            let calls = Self::stop_calls(&mut inner);
            let Some(runner) = inner.addons.runner.take() else {
                return;
            };
            calls.into_iter().map(|c| runner.submit(c)).collect()
        };
        for reply in replies.into_iter().filter_map(|r| r.recv().ok()) {
            self.log_failed_stop(&reply.request, &reply.outcome);
        }
    }

    /// `end stopped` to every usable add-on, then its safe value.
    fn stop_calls(inner: &mut Inner) -> Vec<Request> {
        let ids: Vec<String> = inner.addons.running_ids();
        let ends = ids
            .iter()
            .filter_map(|id| inner.addons.request(id, HookEvent::End(EndResult::Stopped)));
        let mut calls: Vec<Request> = ends.collect();
        calls.extend(Self::safe_calls(inner));
        calls
    }

    fn log_failed_stop(&self, request: &Request, outcome: &Outcome) {
        let Err(cause) = &outcome.result else { return };
        let detail = format!("{} {}", request.event.name(), cause.text());
        let id = request.addon.id.clone();
        if request.event == HookEvent::Start {
            // a failed start leaves the add-on unstarted: a hand switch starts it again
            self.lock().addons.outputs.parked.retain(|s| *s != id);
        }
        self.common
            .append_admin(CONNECTOR, &AdminEvent::HookFailed { id, detail });
    }

    /// One `admin.log` line for `entry`'s hook: name, path and SHA-256, or why it cannot run.
    fn log_hook(&self, by: &str, entry: &Entry) {
        let hook = &entry.config.hook;
        let detail = match &entry.path {
            Ok(path) => match sha256_hex(path) {
                Ok(sha256) => format!("{hook} {} sha256={sha256}", path.display()),
                Err(e) => format!("{hook} {} sha256 unreadable: {e}", path.display()),
            },
            Err(unusable) => format!("{hook} {}", unusable.cause()),
        };
        let id = entry.config.id.clone();
        self.common
            .append_admin(by, &AdminEvent::Hook { id, detail });
    }

    /// After an accepted configuration: reads the add-ons again and writes the `admin.log` hook
    /// line of every add-on added or changed by it (R7).
    pub(in crate::hub) fn read_addons_logged(&self, inner: &mut Inner, by: &str) {
        let before: Vec<AddonConfig> = inner
            .addons
            .entries
            .iter()
            .map(|e| e.config.clone())
            .collect();
        Self::read_addons(inner);
        for entry in &inner.addons.entries {
            if !before.contains(&entry.config) {
                self.log_hook(by, entry);
            }
        }
    }

    /// Reads the configured add-ons again and checks their hooks (at start, after an accepted
    /// configuration, before each job's `start`).
    pub(in crate::hub) fn read_addons(inner: &mut Inner) {
        let configs = inner
            .setup
            .as_ref()
            .map_or_else(Vec::new, |m| m.addons.clone());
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
    pub(in crate::hub) fn check_hooks(
        folders: &HookFolders,
        addons: &[AddonConfig],
    ) -> Result<(), Refused> {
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
}
