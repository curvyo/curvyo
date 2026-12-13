//! How the hub takes `WriteSettings` (ADR fv64): the job machine says whether the lines may go
//! out, one write is in flight at a time and never waits for an owner, and its answer goes to the
//! asking connection alone. Every row the controller took is one `admin.log` line.

use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use curvyo_connector_core::{ControllerCommand, ErrorCode, Event, Message, SettingWrite};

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
    pub fn write_settings(&self, rows: Vec<SettingWrite>, by: &str, now: Instant) -> WriteStart {
        let mut inner = self.lock();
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
        let at = self.at(now);
        let events = match inner.controller.as_mut() {
            Some(controller) => {
                controller.command(&ControllerCommand::WriteSettings { rows }, None, at)
            }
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
                };
                self.append_admin(inner, &by, &event);
                return;
            }
            Event::SettingsWritten { results, table } => {
                Message::SettingsWritten { results, table }
            }
            Event::SettingsWriteFailed { code, text } => error(code, text),
            _ => return,
        };
        if let Some((waiter, _)) = inner.write_waiter.take() {
            let _ = waiter.send(answer);
        }
    }

    /// The controller goes away: a write in flight cannot finish.
    pub(super) fn fail_write(inner: &mut Inner) {
        if let Some((waiter, _)) = inner.write_waiter.take() {
            let _ = waiter.send(error(
                ErrorCode::NotRead,
                "The controller was lost while its settings were written.".to_owned(),
            ));
        }
    }
}
