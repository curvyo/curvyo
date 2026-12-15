//! How the hub takes `ReadSettings` (`specs/0174` J14): the job machine says whether a read may
//! go out, one `$$` is in flight at a time, and its answer goes to the waiting connections only.

use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use curvyo_connector_core::{ControllerCommand, ErrorCode, Event, Message, SettingsSource};

use super::{Hub, Inner};

/// What a `ReadSettings` came to.
pub enum ReadStart {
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
    /// `ReadSettings`: refused in a state that moves, joined when a `$$` is in flight, else sent.
    pub fn read_settings(&self, now: Instant) -> ReadStart {
        let mut inner = self.lock();
        self.turn(&mut inner, &[], now);
        if let Some(why) = inner.machine.settings_read_refusal() {
            return ReadStart::Answer(Box::new(error(ErrorCode::WrongState, why)));
        }
        let (sender, receiver) = channel();
        let joined = !inner.read_waiters.is_empty();
        inner.read_waiters.push(sender);
        if !joined {
            let at = self.at(now);
            let events = match inner.controller.as_mut() {
                Some(controller) => controller.command(&ControllerCommand::ReadSettings, None, at),
                None => vec![Event::SettingsRefused("No controller".to_owned())],
            };
            for event in events {
                self.apply(&mut inner, event, now, &mut Vec::new());
            }
        }
        ReadStart::Wait(receiver)
    }

    /// The `$$` ended: every waiting connection gets the same answer, and none waits any more.
    pub(super) fn finish_read(inner: &mut Inner, event: Event) {
        let answer = match event {
            Event::SettingsRead(settings, table) => {
                inner.known = table.clone();
                Message::SettingsRead {
                    settings,
                    table,
                    locks: inner.lock_list(),
                    source: SettingsSource::Grbl,
                    file: None,
                    cause: None,
                    notes: Vec::new(),
                }
            }
            Event::FileSettingsRead {
                source,
                table,
                file,
                cause,
                notes,
            } => {
                inner.known = table.clone();
                Message::SettingsRead {
                    settings: curvyo_connector_core::ControllerSettings::from_table(&table),
                    table,
                    locks: inner.lock_list(),
                    source,
                    file,
                    cause,
                    notes,
                }
            }
            Event::SettingsNotRead(text) => error(ErrorCode::NotRead, text),
            Event::SettingsNotAvailable => error(
                ErrorCode::NotAvailable,
                "This controller has no settings to read.".to_owned(),
            ),
            Event::SettingsRefused(text) => error(
                ErrorCode::WrongState,
                format!("Settings are not read now: {text}."),
            ),
            _ => return,
        };
        for waiter in inner.read_waiters.drain(..) {
            let _ = waiter.send(answer.clone());
        }
    }

    /// The controller goes away: a read in flight cannot finish.
    pub(super) fn fail_read(inner: &mut Inner) {
        Self::fail_points(inner);
        Self::fail_write(inner);
        Self::finish_read(
            inner,
            Event::SettingsNotRead("The controller was lost while its settings were read.".into()),
        );
    }
}
