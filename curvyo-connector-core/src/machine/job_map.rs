//! The job map of a mill job at the machine, taken from `SubmitJobMap` and stored with its entry
//! (`specs/x0k2-continue-job` adrs X1, X5).

use uuid::Uuid;

use super::{Machine, Output};
use crate::job_list::{Entry, Item};
use crate::job_map::JobMap;
use crate::message::{ErrorCode, State};

/// The refusal of a map that names a line no pass or mark starts at.
const NO_PASS: &str =
    "The map names a line that is no pass of a spindle job or no mark of a laser job.";

impl Machine {
    /// `SubmitJobMap`: the map of the held job or of a job waiting in the list, kept with the job
    /// until it is dropped.
    pub(super) fn submit_map(&mut self, job_id: Uuid, map: JobMap, out: &mut Output) {
        let held = self
            .held
            .as_ref()
            .filter(|h| self.state == State::Ready && h.job.job_id == job_id)
            .map(|h| {
                (
                    crate::assembly::effective_mode(h.job.dialect, h.job.mode),
                    h.job.text.lines().count(),
                )
            });
        // A job of the plain G-code dialect without a mode is a laser job (`Entry::shape`).
        let listed = || {
            self.list
                .get(job_id)
                .map(|i| (i.entry.shape().mode, i.text.lines().count()))
        };
        let settled = self.job_maps.contains_key(&job_id)
            || self
                .list
                .get(job_id)
                .is_some_and(|i| i.entry.interrupted_at.is_some());
        if settled {
            // X1: a map comes once, for a held or waiting job; an interrupted one has its own.
            Self::wrong_state(out);
            return;
        }
        let Some((mode, lines)) = held.or_else(listed) else {
            if self.held.is_some() && self.state == State::Ready {
                Self::error(out, ErrorCode::UnknownJob, "No job with this id is held.");
            } else {
                Self::wrong_state(out);
            }
            return;
        };
        // A canonical job's map names blocks of the canonical text; the connector maps them to the
        // lines of its translation (S1-C23). A line that starts no block is refused as any other.
        let map = match self.blocks.get(&job_id) {
            Some(table) => match table.to_output(&map) {
                Some(mapped) => mapped,
                None => return Self::error(out, ErrorCode::Malformed, NO_PASS),
            },
            None => map,
        };
        if !map.fits(lines, mode) {
            Self::error(out, ErrorCode::Malformed, NO_PASS);
            return;
        }
        self.job_maps.insert(job_id, map);
        if self.list.get(job_id).is_some() {
            self.plan_all();
        }
        out.messages.push(self.status());
    }

    /// `entry` with the map and the change plan this machine holds for its job, for the file that
    /// stores it (adrs X5).
    pub(super) fn carried(&self, mut entry: Entry) -> Entry {
        entry.map = self.job_maps.get(&entry.job_id).cloned();
        entry.change_plan = self.change_plans.get(&entry.job_id).cloned();
        entry
    }

    /// Takes the map and the change plan of the entries a restart found back into the machine.
    pub(super) fn adopt(&mut self, items: &[Item]) {
        for item in items {
            let id = item.entry.job_id;
            // A map that does not fit the text is dropped with the plan (they belong together).
            let lines = item.text.lines().count();
            let mode = item.entry.shape().mode;
            if let Some(map) = item.entry.map.as_ref().filter(|m| m.fits(lines, mode)) {
                self.job_maps.insert(id, map.clone());
            } else if item.entry.map.is_some() {
                continue;
            }
            if let Some(plan) = &item.entry.change_plan {
                self.change_plans.insert(id, plan.clone());
            }
        }
    }
}
