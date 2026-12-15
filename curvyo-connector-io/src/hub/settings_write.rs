//! How the hub takes `WriteSettings` (ADR fv64): the job machine says whether the lines may go
//! out, one write is in flight at a time and never waits for an owner, and its answer goes to the
//! asking connection alone. Every row the controller took is one `admin.log` line.

use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use curvyo_connector_core::{
    ControllerCommand, ErrorCode, Event, Message, SettingWrite, WriteReason, ini::FileHash,
};

use super::{Hub, Inner};
use crate::admin_log::AdminEvent;

/// What a `WriteSettings` came to.
pub enum WriteStart {
    /// Answered at once (a refusal).
    Answer(Box<Message>),
    /// The answer comes later on this channel.
    Wait(Receiver<Message>),
}

fn error(code: ErrorCode, text: String) -> Message {
    Message::Error {
        code,
        message: text,
    }
}

impl Hub {
    /// `WriteSettings` from the owner `by`: refused in a state that moves or while another write
    /// is in flight, else sent. The caller checked the rows (`check_rows`) and the role.
    pub fn write_settings(
        &self,
        rows: Vec<SettingWrite>,
        reason: Option<WriteReason>,
        file_base: Option<FileHash>,
        by: &str,
        now: Instant,
    ) -> WriteStart {
        let mut inner = self.lock();
        let mut split = Self::split_locked(&inner, rows);
        let judged =
            !(split.locked.is_empty() && split.refused.is_empty() && split.unchanged.is_empty());
        if split.open.is_empty() && judged {
            // Every row is locked, out of range or kept: nothing goes to the controller, whatever
            // its state.
            let results = split.merge(Vec::new());
            let table = inner.known.clone();
            return WriteStart::Answer(Box::new(Message::SettingsWritten {
                results,
                table,
                file: None,
            }));
        }
        self.turn(&mut inner, &[], now);
        if let Some(why) = inner.machine.settings_write_refusal() {
            return WriteStart::Answer(Box::new(error(ErrorCode::WrongState, why)));
        }
        if inner.write_waiter.is_some() {
            return WriteStart::Answer(Box::new(error(
                ErrorCode::WrongState,
                "Settings are not written now: A write is in progress.".to_owned(),
            )));
        }
        let (sender, receiver) = channel();
        inner.write_waiter = Some((sender, by.to_owned()));
        inner.write_reason = reason;
        let rows = std::mem::take(&mut split.open);
        inner.write_split = Some(split);
        let at = self.at(now);
        let events = match inner.controller.as_mut() {
            Some(controller) => controller.command(
                &ControllerCommand::WriteSettings { rows, file_base },
                None,
                at,
            ),
            None => vec![Event::SettingsWriteFailed {
                code: ErrorCode::WrongState,
                text: "Settings are not written now: No controller.".to_owned(),
            }],
        };
        for event in events {
            self.apply(&mut inner, event, now, &mut Vec::new());
        }
        WriteStart::Wait(receiver)
    }

    /// Whether a settings write waits for its lines: the messages that move the machine or start
    /// a job are refused meanwhile (a few milliseconds).
    #[must_use]
    pub fn settings_write_in_flight(&self) -> bool {
        self.lock().write_waiter.is_some()
    }

    /// A write event: a taken row is logged, the end answers the asking connection.
    pub(super) fn finish_write(&self, inner: &mut Inner, event: Event) {
        let by = inner
            .write_waiter
            .as_ref()
            .map(|(_, by)| by.clone())
            .unwrap_or_default();
        let answer = match event {
            Event::SettingLogged { key, old, new } => {
                let event = AdminEvent::SettingWritten {
                    key: key.to_string(),
                    old: old.map(|o| o.to_string()).unwrap_or_default(),
                    new: new.as_str().to_owned(),
                    reason: inner.write_reason,
                };
                self.append_admin(inner, &by, &event);
                return;
            }
            Event::FileSettingLogged {
                key,
                old,
                new,
                file,
                backup,
            } => {
                let event = AdminEvent::FileSettingWritten {
                    file,
                    key: key.to_string(),
                    old: old.to_string(),
                    new: new.to_string(),
                    backup,
                };
                self.append_admin(inner, &by, &event);
                return;
            }
            Event::SettingsWritten { results, table } => {
                let results = match inner.write_split.take() {
                    Some(split) => split.merge(results),
                    None => results,
                };
                inner.known = table.clone();
                Message::SettingsWritten {
                    results,
                    table,
                    file: None,
                }
            }
            Event::FileSettingsWritten {
                results,
                table,
                file,
            } => {
                let results = match inner.write_split.take() {
                    Some(split) => split.merge(results),
                    None => results,
                };
                inner.known = table.clone();
                Message::SettingsWritten {
                    results,
                    table,
                    file,
                }
            }
            Event::SettingsWriteFailed { code, text } => {
                inner.write_split = None;
                error(code, text)
            }
            _ => return,
        };
        inner.write_reason = None;
        if let Some((waiter, _)) = inner.write_waiter.take() {
            let _ = waiter.send(answer);
        }
    }

    /// The controller goes away: a write in flight cannot finish.
    pub(super) fn fail_write(inner: &mut Inner) {
        inner.write_split = None;
        if let Some((waiter, _)) = inner.write_waiter.take() {
            let _ = waiter.send(error(
                ErrorCode::NotRead,
                "The controller was lost while its settings were written.".to_owned(),
            ));
        }
    }
}
