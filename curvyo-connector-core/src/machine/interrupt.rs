//! How a started job that ends early stays listed as interrupted (`specs/0118` adrs R1, Frage
//! 390 C, customer 2026-11-25): a Stop, an alarm or a lost controller while it ran.

use std::sync::Arc;

use uuid::Uuid;

use super::Machine;
use super::list::entry_of;
use crate::job_list::{Item, StopPoint};
use crate::millimetres::Millimetres;
use crate::restart::SAME;

impl Machine {
    /// The one place that decides which ends make an interrupted entry: the held job, started
    /// and past its restart line if it is a restart, goes to the list as interrupted at its
    /// acknowledged line with where the machine stood (`exact`). `unbroken` for a Stop: GRBL
    /// keeps its position through the asked reset, so the same machine position proves it until
    /// the next break. `Done { Completed }`, `Failed` and a job that never started never come
    /// here; a connector restart does through `stored::restore`.
    /// A Stop (`unbroken`) names its cause, the connector's exit stop or a stop; an alarm and a
    /// lost controller name none (criterion 119).
    pub(super) fn interrupt(&mut self, unbroken: bool) {
        if self.returning().is_some() {
            // A restart before its line goes back unchanged (R8).
            return;
        }
        let Some(held) = self.held.as_ref() else {
            return;
        };
        let job_id = held.job.job_id;
        let length = self.run_length();
        let mut entry = self.carried(entry_of(held));
        entry.interrupted_at = Some(held.line);
        entry.interrupt_cause = unbroken.then(|| {
            self.exit_stop
                .unwrap_or(crate::message::InterruptCause::Stop)
        });
        entry.stop = Some(StopPoint {
            machine_position: self.mpos,
            work_offset: self.wco,
            run_from: held.from_line.unwrap_or(1),
            exact: true,
            length,
        });
        let item = Item {
            entry,
            text: Arc::clone(&held.job.text),
        };
        // Only a Z write or a contact after this stop counts for its continue.
        self.forget_measure();
        let _old = self.list.remove(job_id);
        self.list.push(item);
        self.unbroken.retain(|(id, _)| *id != job_id);
        if unbroken {
            self.unbroken.push((job_id, self.breaks));
        }
        self.plan_all();
    }

    /// The first machine position after a connector restart, on a machine that cannot home: an
    /// entry the restart brought back counts as unbroken when the head stands within 0.01 mm of
    /// where it was stored, and not at machine zero, which is what a board just switched on reads
    /// (`specs/x0k2-continue-job` criterion 20, Frage vqt3 A, adrs X8). A head that moved on after
    /// the last write, or a board that was reset or switched off, asks for the confirm. The check
    /// runs once; an alarm after it (`ALARM:3` of identify's reset) breaks the proof by `breaks`.
    pub(super) fn prove_restored(&mut self, live: Option<[Millimetres; 3]>) {
        let Some(live) = live else { return };
        let restored = std::mem::take(&mut self.restored);
        if !self.no_home() {
            return;
        }
        let at_zero = live.iter().all(|v| v.0.abs() <= SAME);
        for job_id in restored {
            let stood = self
                .list
                .get(job_id)
                .and_then(|i| i.entry.stop.as_ref())
                .and_then(|s| s.machine_position);
            let there =
                stood.is_some_and(|s| s.iter().zip(live).all(|(a, b)| (a.0 - b.0).abs() <= SAME));
            if there && !at_zero {
                self.unbroken.retain(|(id, _)| *id != job_id);
                self.unbroken.push((job_id, self.breaks));
            }
        }
    }

    /// Whether nothing broke the position since a Stop interrupted `job_id`.
    pub(super) fn unbroken(&self, job_id: Uuid) -> bool {
        self.unbroken
            .iter()
            .any(|(id, breaks)| *id == job_id && *breaks == self.breaks)
    }
}
