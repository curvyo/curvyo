//! Applies an owner's presses to the tool-change guide.

use super::events::{ChangeRefusal, GuideAction};
use super::{Actor, Failure, Guide, Row, RowState};

impl Guide {
    /// An owner pressed `row`. A You row is confirmed; Measure or Release also resumes the job
    /// when every row before it stands.
    ///
    /// # Errors
    /// [`ChangeRefusal`] naming why nothing changed.
    pub fn confirm(&mut self, row: Row, who: &str) -> Result<Vec<GuideAction>, ChangeRefusal> {
        let c = self.current.as_ref().ok_or(ChangeRefusal::NotHere)?;
        let hold = c.hold.ok_or(ChangeRefusal::NotHere)?;
        let (from, to) = self.span(hold);
        if row.actor() != Actor::You || !c.rows[from..to].iter().any(|(r, _)| *r == row) {
            return Err(ChangeRefusal::NotHere);
        }
        if !self.offered() {
            return Err(ChangeRefusal::NotOffered);
        }
        if let Some(failure) = self.failure.clone() {
            return Err(ChangeRefusal::Failed(failure));
        }
        if row.resumes() {
            return self.release(who);
        }
        self.set(row, RowState::Confirmed);
        Ok(vec![GuideAction::Log(self.log_line(row, who))])
    }

    pub(super) fn span(&self, hold: usize) -> (usize, usize) {
        let c = self.current.as_ref();
        let starts = c.map_or(&[][..], |c| &c.starts[..]);
        let rows = c.map_or(0, |c| c.rows.len());
        (
            starts.get(hold).copied().unwrap_or(0),
            starts.get(hold + 1).copied().unwrap_or(rows),
        )
    }

    pub(super) fn log_line(&self, row: Row, who: &str) -> String {
        let c = self.current.as_ref();
        let change = c.map_or(0, |c| c.change);
        format!(
            "change-confirm {} {} {} {who}",
            change + 1,
            self.plan.changes.get(change).map_or(0, |p| p.tool),
            row.key()
        )
    }

    /// The first row before the last one of the hold that stands open, if any.
    pub(super) fn first_open(&self, hold: usize) -> Option<Row> {
        let c = self.current.as_ref()?;
        let (from, to) = self.span(hold);
        let last = to.checked_sub(1)?;
        c.rows[from..last]
            .iter()
            .find(|(r, s)| match r.actor() {
                Actor::You => *s != RowState::Confirmed,
                Actor::Automatic => {
                    matches!(
                        r,
                        Row::Stopped | Row::ProbeTouched | Row::ZSet | Row::LengthStored
                    ) && *s != RowState::Done
                }
            })
            .map(|(r, _)| *r)
    }

    /// Whether the last row can be pressed now.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.offered()
            && self.failure.is_none()
            && self
                .current
                .as_ref()
                .and_then(|c| c.hold)
                .is_some_and(|h| self.first_open(h).is_none())
    }

    pub(super) fn release(&mut self, who: &str) -> Result<Vec<GuideAction>, ChangeRefusal> {
        let hold = self
            .current
            .as_ref()
            .and_then(|c| c.hold)
            .ok_or(ChangeRefusal::NotHere)?;
        if let Some(open) = self.first_open(hold) {
            return Err(ChangeRefusal::Open(open));
        }
        let change = self.change().cloned().ok_or(ChangeRefusal::NotHere)?;
        let (_, to) = self.span(hold);
        let row = self
            .current
            .as_ref()
            .and_then(|c| c.rows.get(to.checked_sub(1)?))
            .map(|(r, _)| *r)
            .ok_or(ChangeRefusal::NotHere)?;
        // The hold before the probe: the Measure of a manual change, the tool in the holder of a
        // changer's.
        let first_measure = matches!(row, Row::Measure | Row::ToolInHolder);
        if first_measure && self.probe_pin == Some(true) {
            self.failure = Some(Failure::ProbeClosed);
            return Err(ChangeRefusal::Failed(Failure::ProbeClosed));
        }
        self.set(row, RowState::Confirmed);
        self.contact = None;
        let mut actions = vec![GuideAction::Log(self.log_line(row, who))];
        let to_safe_z = self.moved.then_some(self.plan.safe_z.0);
        actions.push(GuideAction::Resume { to_safe_z });
        let more = hold + 1 < change.holds.len();
        if let Some(c) = self.current.as_mut() {
            c.hold = None;
        }
        if !more {
            self.current = None;
        }
        Ok(actions)
    }

    /// The Resume of the hold: presses its last row (Measure or Release).
    ///
    /// # Errors
    /// [`ChangeRefusal`] when a row before it stands open or the change stands for a failure.
    pub fn resume(&mut self, who: &str) -> Result<Vec<GuideAction>, ChangeRefusal> {
        if let Some(failure) = self.failure.clone() {
            return Err(ChangeRefusal::Failed(failure));
        }
        let c = self.current.as_ref().ok_or(ChangeRefusal::NotHere)?;
        let hold = c.hold.ok_or(ChangeRefusal::NotHere)?;
        let (_, to) = self.span(hold);
        let last = c
            .rows
            .get(to.checked_sub(1).ok_or(ChangeRefusal::NotHere)?)
            .map(|(r, _)| *r)
            .ok_or(ChangeRefusal::NotHere)?;
        self.confirm(last, who)
    }

    /// Retry after a probe that did not touch (owner): `$X`, the safe Z, the measuring lines again.
    ///
    /// # Errors
    /// [`ChangeRefusal::NotHere`] when no probe failure stands.
    pub fn retry(&mut self) -> Result<Vec<GuideAction>, ChangeRefusal> {
        // Only a measuring line that did not touch is replayed; an empty pocket is the
        // controller's, and Curvyo sends no motion for it (S9-C10).
        if !matches!(
            self.failure,
            Some(Failure::ProbeNoContact { .. } | Failure::SensorNotTriggered { .. })
        ) {
            return Err(ChangeRefusal::NotHere);
        }
        let (first, last) = self.measure_lines().ok_or(ChangeRefusal::NotHere)?;
        self.failure = None;
        self.contact = None;
        self.set(Row::ProbeTouched, RowState::Waiting);
        if let Some(c) = self.current.as_mut() {
            c.hold = None;
        }
        Ok(vec![GuideAction::Replay {
            first,
            last,
            safe_z: self.plan.safe_z.0,
        }])
    }
}
