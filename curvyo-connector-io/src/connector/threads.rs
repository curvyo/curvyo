//! The threads of each machine: its controller link with the supervisor, the clock of its
//! maintenance tasks, its input hook. A machine that is added or removed while the connector runs
//! starts or ends only its own (`specs/0177` MM7).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use curvyo_connector_core::MachineId;

use super::{Connector, locked};
use crate::grbl::Timing;
use crate::hooks::HookFolders;
use crate::hooks::inputs::{self, Endpoint};
use crate::hub::{ControllerChoice, Hub};

/// The hook programs of a connector: their folders, the limit of a call, and where an input hook
/// connects to.
pub(crate) struct Hooks {
    pub(crate) folders: HookFolders,
    pub(crate) limit: Duration,
    pub(crate) endpoint: Endpoint,
}

/// What a running server gives each machine; the threads that run.
struct Threads {
    timing: Timing,
    hooks: Option<Hooks>,
    running: Vec<Running>,
}

/// The threads of one machine, which end with its own flag.
struct Running {
    machine: MachineId,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Running {
    fn join(self) {
        for thread in self.threads {
            let _ = thread.join();
        }
    }
}

impl Threads {
    fn start(&mut self, hub: &Arc<Hub>, choice: ControllerChoice) {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = || Arc::clone(&stop);
        let mut threads = vec![
            crate::service_tick::spawn(Arc::clone(hub), flag()),
            crate::supervisor::spawn(Arc::clone(hub), choice, self.timing, flag()),
        ];
        threads.extend(self.input_hook(hub, flag()));
        self.running.push(Running {
            machine: hub.machine_id(),
            stop,
            threads,
        });
    }

    fn input_hook(&self, hub: &Arc<Hub>, stop: Arc<AtomicBool>) -> Option<JoinHandle<()>> {
        let hooks = self.hooks.as_ref()?;
        let hub = Arc::clone(hub);
        Some(inputs::spawn(
            hub,
            hooks.folders.clone(),
            hooks.endpoint,
            stop,
        ))
    }
}

/// The threads of a connector; empty for one without a server and once it stops.
#[derive(Default)]
pub(crate) struct MachineThreads(std::sync::Mutex<Option<Threads>>);

impl Connector {
    /// The server starts the threads of every machine with the controller of its entry; those of
    /// a machine that is added later follow.
    pub(crate) fn start_threads(&self, timing: Timing, choices: Vec<ControllerChoice>) {
        let mut threads = Threads {
            timing,
            hooks: None,
            running: Vec::new(),
        };
        for (hub, choice) in self.hubs().iter().zip(choices) {
            threads.start(hub, choice);
        }
        *locked(&self.threads.0) = Some(threads);
    }

    /// Every machine gets its hooks: the `first` ones here, one that is added later when it comes.
    /// Called before a connection is served, so none can come in between; [`Self::start_hooks`]
    /// follows.
    pub(crate) fn set_hooks(&self, first: &[Arc<Hub>], hooks: Hooks) {
        for hub in first {
            hub.set_hooks(hooks.folders.clone(), hooks.limit);
        }
        if let Some(threads) = locked(&self.threads.0).as_mut() {
            threads.hooks = Some(hooks);
        }
    }

    /// The audit lines and `end stopped` of the `first` machines (ADR gy9m R6, R7), then their
    /// input hooks, once the connector listens. A machine that was added meanwhile started its own.
    pub(crate) fn start_hooks(&self, first: &[Arc<Hub>]) {
        let limit = locked(&self.threads.0)
            .as_ref()
            .and_then(|t| Some(t.hooks.as_ref()?.limit));
        let Some(limit) = limit else { return };
        for hub in first {
            hub.start_hooks(limit);
        }
        let mut threads = locked(&self.threads.0);
        let Some(threads) = threads.as_mut() else {
            return;
        };
        for hub in first {
            let id = hub.machine_id();
            let Some(at) = threads.running.iter().position(|r| r.machine == id) else {
                continue;
            };
            let stop = Arc::clone(&threads.running[at].stop);
            let hook = threads.input_hook(hub, stop);
            threads.running[at].threads.extend(hook);
        }
    }

    /// Where hooks are read from; `None` when the server reads none.
    pub(super) fn hook_folders(&self) -> Option<HookFolders> {
        let threads = locked(&self.threads.0);
        let hooks = threads.as_ref()?.hooks.as_ref()?;
        Some(hooks.folders.clone())
    }

    /// The limits of the controllers' links.
    pub(super) fn timing(&self) -> Timing {
        let threads = locked(&self.threads.0);
        threads.as_ref().map_or_else(Timing::default, |t| t.timing)
    }

    /// Tells `hub`, which is new, where its hooks are.
    pub(super) fn give_hooks(&self, hub: &Hub) {
        let hooks = locked(&self.threads.0)
            .as_ref()
            .and_then(|t| t.hooks.as_ref())
            .map(|h| (h.folders.clone(), h.limit));
        if let Some((folders, limit)) = hooks {
            hub.set_hooks(folders, limit);
        }
    }

    /// Starts the threads of `hub`, unless the connector is stopping.
    pub(super) fn start_machine(&self, hub: &Arc<Hub>, choice: ControllerChoice) {
        if let Some(threads) = locked(&self.threads.0).as_mut() {
            threads.start(hub, choice);
        }
    }

    /// Ends the threads of `machine` and waits for them; its link is closed then.
    pub(super) fn stop_machine(&self, machine: MachineId) {
        let ended = locked(&self.threads.0).as_mut().and_then(|threads| {
            let at = threads.running.iter().position(|r| r.machine == machine)?;
            Some(threads.running.remove(at))
        });
        if let Some(running) = ended {
            running.stop.store(true, Ordering::Relaxed);
            running.join();
        }
    }

    /// Ends the threads of all machines at once and waits for them; none starts after it.
    pub(crate) fn stop_threads(&self) {
        let Some(threads) = locked(&self.threads.0).take() else {
            return;
        };
        for running in &threads.running {
            running.stop.store(true, Ordering::Relaxed);
        }
        threads.running.into_iter().for_each(Running::join);
    }
}
