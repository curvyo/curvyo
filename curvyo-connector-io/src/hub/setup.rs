//! A machine's own entry of the configuration: taken at the start, by the first setup and by a
//! change (ADR 0071 decisions 1 to 4, `specs/0177` MM6).

use std::sync::atomic::Ordering;

use curvyo_connector_core::{
    ConnectorMachine, ControllerConfig, DeviceKey, ErrorCode, Event, LogLevel, Message, StartRule,
    State,
};

use super::{Hub, HubMode, Inner, Refused};
use crate::claims::Claim;
use crate::connector::changes_setup;
use crate::hooks::HookFolders;
use crate::machine_dir::MachineFile;

/// Why a closed machine takes no start.
const CLOSED: &str = "The connector is being changed or shut down; try again in a moment.";

/// What begins a job or a motion; the press at the host starts what waits for it.
fn starts(event: &Event) -> bool {
    let Event::Message(message, _) = event else {
        return *event == Event::LocalStartPressed;
    };
    matches!(
        message,
        Message::SubmitJob { .. }
            | Message::Start { .. }
            | Message::RestartFromLine { .. }
            | Message::ContinueJob { .. }
            | Message::Home
            | Message::Jog { .. }
            | Message::JogBy { .. }
            | Message::MovePath { .. }
            | Message::GoToPoint { .. }
            | Message::FireTest { .. }
            | Message::Probe { .. }
    )
}

impl Hub {
    /// Sets the mode of a hub that stands alone; a [`crate::connector::Connector`] sets it for
    /// all its machines.
    pub fn set_mode(&self, mode: HubMode) {
        let mut mode = mode;
        let entry = match &mut mode {
            HubMode::Configured(config) => {
                config.name_sole(self.machine.id);
                let mine = |m: &&ConnectorMachine| m.id == Some(self.machine.id);
                config.machines.iter().find(mine).cloned()
            }
            _ => None,
        };
        self.common.set_mode(mode);
        if let Some(entry) = entry {
            self.set_up(entry);
        }
    }

    /// The machine starts with `entry` and the controller it was made with.
    pub(crate) fn set_up(&self, entry: ConnectorMachine) {
        let mut inner = self.lock();
        inner.setup = Some(entry);
        self.rebuild(&mut inner, &self.controller, StartRule::OwnerConfirms);
    }

    /// Keeps `machine.json` in step; a failure is a terminal line, the setup stands.
    pub(crate) fn describe(&self, entry: &ConnectorMachine) {
        if let Err(e) = self.machine.describe(&MachineFile::of(entry)) {
            let line = format!("Cannot describe the machine: {e}");
            let _ = self.notices.send_at(LogLevel::Error, line);
        }
    }

    /// Whether the hooks `entry` names can run.
    pub(crate) fn check_setup_hooks(&self, entry: &ConnectorMachine) -> Result<(), Refused> {
        let folders = self.lock().addons.folders.clone();
        Self::check_hooks_in(folders.as_ref(), entry)
    }

    /// The same before the machine has a hub; without `folders` the system's are looked in.
    pub(crate) fn check_hooks_in(
        folders: Option<&HookFolders>,
        entry: &ConnectorMachine,
    ) -> Result<(), Refused> {
        let system = HookFolders::system();
        let folders = folders.unwrap_or(&system);
        Self::check_hooks(folders, &entry.addons)?;
        Self::check_input_hooks(folders, &entry.inputs)
    }

    /// Its state and how many jobs wait in its list, both of one moment.
    pub(crate) fn load(&self) -> (State, usize) {
        let inner = self.lock();
        let waiting = match inner.machine.job_list() {
            Message::JobList { waiting, .. } => waiting.len(),
            _ => 0,
        };
        (inner.machine.state(), waiting)
    }

    /// The machine is about to be removed and its threads have ended: it has no controller, and
    /// who waits for an answer of it is told so.
    pub(crate) fn let_go(&self) {
        let mut inner = self.lock();
        inner.controller = None;
        inner.supervisor = None;
        Self::fail_read(&mut inner);
    }

    /// The machine was removed, after [`Self::let_go`]: its add-ons are off, it writes nothing any
    /// more and is told nobody; a connection may hold it for a moment longer.
    pub(crate) fn retire(&self) {
        self.end_hooks();
        let inputs = {
            let mut inner = self.lock();
            inner.frozen = true;
            inner.store.flush();
            inner.subscribers.clear();
            inner.setup.take().map_or_else(Vec::new, |m| m.inputs)
        };
        for input in &inputs {
            self.forget_input(input);
        }
    }

    /// Takes `device` for this machine before its link opens it.
    ///
    /// # Errors
    /// The name of the machine that has it.
    pub(crate) fn claim(&self, device: DeviceKey) -> Result<Claim, String> {
        let device = match device {
            DeviceKey::Serial(port) => DeviceKey::Serial(self.common.devices.resolve(&port)),
            other => other,
        };
        self.common
            .claims
            .claim(self.machine.id, device)
            .map_err(|by| {
                let config = self.common.config();
                let entries = config.iter().flat_map(|c| &c.machines);
                entries
                    .filter(|m| m.id == Some(by))
                    .map(|m| m.name.clone())
                    .next()
                    .unwrap_or_else(|| "another machine".to_owned())
            })
    }

    /// Takes `is` in place of `was`; a new controller follows with [`Hub::install`]. A changed
    /// name alone touches nothing else.
    pub(crate) fn take_setup(
        &self,
        was: Option<&ConnectorMachine>,
        is: &ConnectorMachine,
        by: &str,
    ) {
        let mut inner = self.lock();
        inner.setup = Some(is.clone());
        inner.machine.set_require_home(is.require_home);
        if was.is_none_or(|was| changes_setup(was, is)) {
            self.read_addons_logged(&mut inner, by);
        }
        let had = was.map_or(&[][..], |was| &was.inputs);
        self.inputs_changed((had, &is.inputs), by);
    }

    /// Tells the followers the connector's name, mode and owner again.
    pub(crate) fn tell_welcome(&self) {
        self.publish_welcome(&mut self.lock());
    }

    /// Installs the controller of a configuration at once, so no message meets the old machine
    /// after the answer to `ApplyConfig`; then asks the supervisor to swap the controller's
    /// thread (only while no job is held, addendum D8).
    pub(crate) fn install(&self, config: ControllerConfig) {
        let choice = crate::controllers::controller_for(&config, crate::grbl::Timing::default());
        let mut inner = self.lock();
        self.rebuild(&mut inner, &choice, StartRule::OwnerConfirms);
        if let Some(supervisor) = &inner.supervisor {
            let _ = supervisor.send(config);
        }
    }

    /// No start is taken until as many [`Hub::open_for_starts`]
    /// (`crate::connector::Closing` counts them).
    pub(crate) fn close_for_starts(&self) {
        self.closing.fetch_add(1, Ordering::Relaxed);
    }

    /// Ends one [`Hub::close_for_starts`].
    pub(crate) fn open_for_starts(&self) {
        self.closing.fetch_sub(1, Ordering::Relaxed);
    }

    fn is_closed(&self) -> bool {
        self.closing.load(Ordering::Relaxed) > 0 || self.common.is_closed()
    }

    /// Run next's start of the next job, unless the machine is closed: then the start waits in
    /// `inner` for [`Hub::take_held_next`], since a refused `Shutdown` must not end the chain.
    pub(super) fn next_or_hold(&self, inner: &mut Inner, next: Event) -> Option<Event> {
        if !self.is_closed() {
            return Some(next);
        }
        inner.held_next = Some(next);
        None
    }

    /// The start that waited while the machine was closed, once it is open again. The machine
    /// checks it as it checks any: a job ended since, or the list changed.
    pub(super) fn take_held_next(&self, inner: &mut Inner) -> Option<Event> {
        (!self.is_closed())
            .then(|| inner.held_next.take())
            .flatten()
    }

    /// The refusal of `event` on a closed machine. Read under the machine's lock, which the
    /// one who closed it takes next: the start is refused here or seen there.
    pub(super) fn closed_refusal(&self, inner: &Inner, event: &Event) -> Option<Message> {
        if !self.is_closed() || !starts(event) {
            return None;
        }
        let text = if inner.machine.exits_after_job() {
            curvyo_connector_core::EXITS_AFTER_JOB
        } else {
            CLOSED
        };
        Some(Message::Error {
            code: ErrorCode::WrongState,
            message: text.to_owned(),
        })
    }
}
