//! How the hub takes `ReadPoints` and `SetPoint` (`specs/3q0n` slice 4c, ADR sznq): the job
//! machine says whether the lines may go out, one operation is in flight at a time and never
//! waits for an owner, a locked row sends nothing, and the answer goes to the asking connection
//! alone.

use std::sync::mpsc::channel;
use std::time::Instant;

use curvyo_connector_core::{
    ControllerCommand, ErrorCode, Event, Message, PointKey, PointSet, PointsTable, SettingKey,
    WriteOutcome,
};

use super::settings_write::WriteStart as PointsStart;
use super::{Hub, Inner};
use crate::admin_log::AdminEvent;

fn error(code: ErrorCode, text: &str) -> Message {
    Message::Error {
        code,
        message: text.to_owned(),
    }
}

impl Hub {
    /// `ReadPoints`: refused in a state that moves or while another points operation runs.
    pub fn read_points(&self, now: Instant) -> PointsStart {
        let mut inner = self.lock();
        self.turn(&mut inner, &[], now);
        if let Some(why) = inner.machine.points_read_refusal() {
            return PointsStart::Answer(Box::new(error(ErrorCode::WrongState, &why)));
        }
        self.start_points(&mut inner, &ControllerCommand::ReadPoints, "", now)
    }

    /// `SetPoint` from the owner `by`: a locked row answers `Locked` with zero bytes, a state
    /// that moves or an operation in flight is refused, else the line goes out.
    pub fn set_point(&self, key: PointKey, how: PointSet, by: &str, now: Instant) -> PointsStart {
        let mut inner = self.lock();
        let lock_key = if how == PointSet::Activate {
            SettingKey::active_system()
        } else {
            SettingKey::of_point(key)
        };
        if inner.locks().contains_key(&lock_key) {
            return PointsStart::Answer(Box::new(Message::PointsWritten {
                outcome: WriteOutcome::Locked,
                points: inner.points_known.clone(),
            }));
        }
        self.turn(&mut inner, &[], now);
        if let Some((code, why)) = inner.machine.point_write_refusal(key, how) {
            return PointsStart::Answer(Box::new(error(code, &why)));
        }
        self.start_points(
            &mut inner,
            &ControllerCommand::SetPoint { key, how },
            by,
            now,
        )
    }

    fn start_points(
        &self,
        inner: &mut Inner,
        command: &ControllerCommand,
        by: &str,
        now: Instant,
    ) -> PointsStart {
        if inner.points_waiter.is_some() {
            return PointsStart::Answer(Box::new(error(
                ErrorCode::WrongState,
                "Points are busy: another read or write is in progress.",
            )));
        }
        let (sender, receiver) = channel();
        inner.points_waiter = Some((sender, by.to_owned()));
        let at = self.at(now);
        let events = match inner.controller.as_mut() {
            Some(controller) => controller.command(command, None, at),
            None => vec![Event::PointsRefused("No controller".to_owned())],
        };
        for event in events {
            self.apply(inner, event, now, &mut Vec::new());
        }
        PointsStart::Wait(receiver)
    }

    /// The end of a points operation: the answer goes to the waiting connection.
    pub(super) fn finish_points(&self, inner: &mut Inner, event: Event) {
        let by = inner
            .points_waiter
            .as_ref()
            .map(|(_, by)| by.clone())
            .unwrap_or_default();
        let answer = match event {
            Event::PointsRead(points) => {
                inner.points_known = points.clone();
                Message::PointsRead {
                    points,
                    locks: inner.lock_list(),
                }
            }
            Event::PointsNotRead(text) => error(ErrorCode::NotRead, &text),
            Event::PointsRefused(text) => error(
                ErrorCode::WrongState,
                &format!("Points are not read now: {text}."),
            ),
            Event::PointsDone {
                outcome,
                line,
                points,
            } => {
                if outcome == WriteOutcome::Written {
                    self.common
                        .append_admin(&by, &AdminEvent::PointSet { line });
                }
                if points != PointsTable::default() {
                    inner.points_known = points.clone();
                }
                Message::PointsWritten { outcome, points }
            }
            _ => return,
        };
        if let Some((waiter, _)) = inner.points_waiter.take() {
            let _ = waiter.send(answer);
        }
    }

    /// The controller goes away: a points operation in flight cannot finish.
    pub(super) fn fail_points(inner: &mut Inner) {
        if let Some((waiter, _)) = inner.points_waiter.take() {
            let _ = waiter.send(error(
                ErrorCode::NotRead,
                "The controller was lost while its points were read.",
            ));
        }
    }
}
