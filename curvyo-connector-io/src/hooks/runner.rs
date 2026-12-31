//! The hook runner (ADR gy9m R4; criteria 49, 51): one thread, one call at a time, each request
//! with its own reply channel, so the hub never waits for a hook under its lock.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use curvyo_connector_core::MachineId;
use curvyo_connector_core::addon::{AddonConfig, HookEvent, environment};

use super::spawn::{Outcome, call};

/// One call: the add-on, its hook's path, the event.
#[derive(Debug, Clone)]
pub struct Request {
    /// The add-on.
    pub addon: AddonConfig,
    /// The hook's canonical path.
    pub path: PathBuf,
    /// The event.
    pub event: HookEvent,
}

/// The answer to one [`Request`].
#[derive(Debug, Clone)]
pub struct Reply {
    /// The request.
    pub request: Request,
    /// What the call gave.
    pub outcome: Outcome,
}

/// The runner thread's queue.
#[derive(Debug, Clone)]
pub struct Runner {
    queue: Sender<(Request, Sender<Reply>)>,
}

impl Runner {
    /// A runner thread of `machine` whose calls are killed after `limit` ([`super::HOOK_TIMEOUT`] in the
    /// server).
    #[must_use]
    pub fn new(limit: Duration, machine: MachineId) -> Self {
        let (queue, calls) = channel::<(Request, Sender<Reply>)>();
        thread::spawn(move || {
            for (request, reply) in calls {
                let env = environment(request.event, &request.addon, machine);
                let outcome = call(&request.path, &env, limit);
                let _ = reply.send(Reply { request, outcome });
            }
        });
        Self { queue }
    }

    /// Queues `request`; its reply arrives on the receiver.
    #[must_use]
    pub fn submit(&self, request: Request) -> Receiver<Reply> {
        let (sender, receiver) = channel();
        let _ = self.queue.send((request, sender));
        receiver
    }
}
