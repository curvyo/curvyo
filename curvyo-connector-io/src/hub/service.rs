//! The hub's maintenance tasks (`specs/zxzg-machine-maintenance` MM2 to MM4): job time counted
//! from the state changes, `service.json` written on every change and once a minute while a job
//! runs, and the push to the connections that asked for the tasks.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use curvyo_connector_core::{ErrorCode, Message, Peer, RunClock, ServiceError, ServiceList, State};
use time::OffsetDateTime;

use super::{Hub, Inner};
use crate::admin_log::AdminEvent;
use crate::job_log::log_time;

/// How often the counters of a run in progress are written.
const CHECKPOINT: Duration = Duration::from_secs(60);

/// The tasks, the clock and the connections that follow them.
pub(super) struct ServiceState {
    list: ServiceList,
    clock: RunClock,
    subscribers: Vec<Sender<Message>>,
    written: Duration,
}

impl ServiceState {
    pub(super) fn new(list: ServiceList) -> Self {
        Self {
            list,
            clock: RunClock::default(),
            subscribers: Vec::new(),
            written: Duration::ZERO,
        }
    }
}

fn now_stamp() -> String {
    log_time(OffsetDateTime::now_utc())
}

fn refusal(error: &ServiceError) -> Message {
    let code = match error {
        ServiceError::Unknown(_) => ErrorCode::UnknownTask,
        // No call carries a file: `Format` and `Duplicate` come only from a restart.
        ServiceError::Name
        | ServiceError::Interval
        | ServiceError::TooMany
        | ServiceError::NoId
        | ServiceError::Duplicate(_)
        | ServiceError::Format(_) => ErrorCode::Malformed,
    };
    Message::Error {
        code,
        message: error.to_string(),
    }
}

impl Inner {
    fn service_message(&self) -> Message {
        Message::ServiceTasks {
            tasks: self.service.list.entries(),
        }
    }

    /// Writes `service.json` and tells the connections that follow the tasks.
    fn service_changed(&mut self, at: Duration) {
        if !self.frozen {
            self.store.write_service(&self.service.list.stored());
        }
        self.service.written = at;
        let message = self.service_message();
        self.service
            .subscribers
            .retain(|s| s.send(message.clone()).is_ok());
    }
}

impl Inner {
    /// A job state change: a run that just left `Running` adds its seconds to every task.
    pub(super) fn service_observe(&mut self, before: State, at: Duration) {
        let after = self.machine.state();
        if let Some(seconds) = self.service.clock.observe(before, after, at)
            && seconds > 0
            && !self.service.list.tasks().is_empty()
        {
            self.service.list.add_run(seconds);
            self.service_changed(at);
        }
    }

    /// While a job runs, the counters are written once a minute, so a power cut loses at most
    /// that; the clients hear of it only when a task became due.
    pub(super) fn service_checkpoint(&mut self, at: Duration) {
        if at.saturating_sub(self.service.written) < CHECKPOINT {
            return;
        }
        let Some(seconds) = self.service.clock.checkpoint(at) else {
            return;
        };
        if self.service.list.tasks().is_empty() {
            return;
        }
        let due = self.service.list.due_count();
        self.service.list.add_run(seconds);
        if self.service.list.due_count() == due {
            if !self.frozen {
                self.store.write_service(&self.service.list.stored());
            }
            self.service.written = at;
        } else {
            self.service_changed(at);
        }
    }
}

impl Inner {
    /// Before the store freezes (an exit or reset that stops a job): the run so far is added and
    /// written now, as the frozen store would drop the count its end brings.
    pub(super) fn service_flush(&mut self, at: Duration) {
        let Some(seconds) = self.service.clock.checkpoint(at) else {
            return;
        };
        if seconds > 0 && !self.service.list.tasks().is_empty() {
            self.service.list.add_run(seconds);
            self.service_changed(at);
        }
    }
}

impl Hub {
    /// The tasks as the answer to `GetServiceTasks`, and the receiver of every change after.
    pub fn subscribe_service(&self) -> (Message, Receiver<Message>) {
        let mut inner = self.lock();
        let (sender, receiver) = channel();
        inner.service.subscribers.push(sender);
        (inner.service_message(), receiver)
    }

    /// An add, edit, remove or mark done of the paired client `peer` (the access table judged
    /// it already): `ServiceTasks` as the answer, or the refusal.
    pub fn service_call(&self, message: Message, peer: &Peer, now: Instant) -> Message {
        let mut inner = self.lock();
        let at = self.at(now);
        let result = self.service_apply(&mut inner, message, peer);
        match result {
            Ok(true) => inner.service_changed(at),
            Ok(false) => {}
            Err(error) => return refusal(&error),
        }
        inner.service_message()
    }

    /// Changes the list; whether anything changed.
    fn service_apply(
        &self,
        inner: &mut Inner,
        message: Message,
        peer: &Peer,
    ) -> Result<bool, ServiceError> {
        let list = &mut inner.service.list;
        let event = match message {
            Message::AddServiceTask {
                name,
                interval_tenths,
            } => {
                let id = crate::job_send::new_job_id().map_err(|_| ServiceError::NoId)?;
                list.add(id, &name, interval_tenths, &now_stamp())?;
                let name = list.tasks().last().map(|t| t.name.clone()).unwrap_or(name);
                AdminEvent::ServiceAdded {
                    name,
                    interval_tenths,
                }
            }
            Message::EditServiceTask {
                task_id,
                name,
                interval_tenths,
            } => {
                list.edit(task_id, &name, interval_tenths)?;
                let name = list
                    .tasks()
                    .iter()
                    .find(|t| t.task_id == task_id)
                    .map_or(name, |t| t.name.clone());
                AdminEvent::ServiceEdited {
                    name,
                    interval_tenths,
                }
            }
            Message::RemoveServiceTask { task_id } => AdminEvent::ServiceRemoved {
                name: list.remove(task_id)?,
            },
            Message::MarkServiceDone { task_id } => match list.mark_done(task_id, &now_stamp())? {
                Some((name, counted)) => AdminEvent::ServiceDone {
                    name,
                    counted_s: counted.0,
                },
                None => return Ok(false),
            },
            _ => return Ok(false),
        };
        self.append_admin(inner, &peer.name, &event);
        Ok(true)
    }

    /// What a restart found: a dropped `service.json` is named in `admin.log`.
    pub(super) fn log_service_restore(&self, dropped: Option<&str>) {
        let Ok(inner) = self.inner.lock() else { return };
        if let Some(detail) = dropped {
            let event = AdminEvent::ServiceDropped {
                detail: detail.to_owned(),
            };
            self.append_admin(&inner, "", &event);
        }
    }
}
