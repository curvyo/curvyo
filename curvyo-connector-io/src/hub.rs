//! One machine of a connector: its job machine, its controller and its records, held under one
//! lock that no other machine waits for (`specs/0177` MM7).

mod addons;
mod apply;
mod exit;
mod failed;
pub(crate) use failed::guarded;
mod fire;
mod frame_loop;
pub(crate) use frame_loop::is_frame_loop;
mod jog_arm;
mod journal;
mod link;
mod linuxcnc;
mod locks;
mod machine_config;
mod machines;
mod motion;
mod points;
mod refused;
mod service;
mod settings;
mod settings_read;
mod settings_write;
mod setup;
#[cfg(test)]
mod side_by_side_tests;
mod stop_only;
mod tool_table;

use std::collections::HashSet;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ConnectorMachine, ControllerInfo, Event, Machine, MachineSummary, Message, Peer, State,
};
use uuid::Uuid;

use crate::admin_log::AdminEvent;
use crate::connector::common::Common;
use crate::controller::Controller;
use crate::job_log::{JobLog, LogPeople, LogResult};
use crate::job_store::{self, JobStore};
use crate::machine_dir::{self, MachineDir};
use crate::notices::Notices;
use crate::ports::Devices;

pub use crate::connector::{ExitReason, HubMode};
pub use addons::outputs::OutputStart;
use failed::Failure;
use link::{controller_of, machine_for, serial_port_of};
pub use locks::Origin;
pub use refused::Refused;
pub use service::wall_now;
pub use settings::{
    ControllerChoice, DuetSettings, FakeSettings, HubSettings, LinuxcncSettings, SerialSettings,
    SmoothieLink, SmoothieSettings, TcpSettings, UsbSettings,
};
pub use settings_read::ReadStart;
pub use settings_read::ReadStart as FireStart;
pub use settings_write::WriteStart;
pub use settings_write::WriteStart as PointsStart;

pub(crate) struct Inner {
    pub(crate) machine: Machine,
    controller: Option<Box<dyn Controller>>,
    info: Option<ControllerInfo>,
    subscribers: Vec<Sender<Message>>,
    pub(crate) job_name: String,
    /// The jobs announced lately, by id, for the log line of a refusal.
    submitted: Vec<(Uuid, String)>,
    /// The job list's files in the state directory.
    store: JobStore,
    /// The texts on disk or on their way.
    stored_ids: HashSet<Uuid>,
    /// `list.json` as last written, and when its line was.
    last_stored: Option<(curvyo_connector_core::StoredList, Duration)>,
    /// The job list is not written any more (the connector is stopping a running job).
    frozen: bool,
    /// A restart ended before its line: the state change it causes writes no result line.
    pub(crate) restart_returned: bool,
    /// The maintenance tasks and the clock that counts job time into them.
    service: service::ServiceState,
    /// The stored machine config and the connections that follow it.
    machine_config: machine_config::ConfigState,
    /// The stored tool table and the connections that follow it.
    tool_table: tool_table::TableState,
    pub(crate) notices: Notices,
    /// What stops a controller that panicked and tries it again.
    failure: Failure,
    /// Bytes the controller produced outside the serial thread's turn.
    pending_write: Vec<u8>,
    /// Run next's start that came while the machine was closed.
    held_next: Option<Event>,
    /// This machine's entry of the configuration, in configured mode.
    setup: Option<ConnectorMachine>,
    /// The connections that wait for the answer of the one `$$` in flight (`specs/0174` J14).
    read_waiters: Vec<Sender<Message>>,
    /// The connection that waits for the one settings write in flight (ADR fv64), and its name.
    write_waiter: Option<(Sender<Message>, String)>,
    /// Why the write in flight is made (ADR p4a3 decision 4); its `admin.log` lines name it.
    write_reason: Option<curvyo_connector_core::WriteReason>,
    /// The connection that waits for the one fire step in flight, and where its answer goes.
    fire_waiter: Option<(u64, Sender<Message>)>,
    /// The `admin.log` line of the fire step in flight, written once it did not end refused.
    fire_log: Option<(String, crate::admin_log::AdminEvent)>,
    /// Where a controller change goes: the supervisor of the controller thread.
    supervisor: Option<Sender<curvyo_connector_core::ControllerConfig>>,
    /// The serial port the current controller choice names; a serial thread of another port
    /// (one a new configuration replaced) attaches and loses nothing.
    serial_port: Option<String>,
    /// The add-on hooks (ADR gy9m).
    addons: addons::AddonState,
    /// The settings locks of foreground mode, in memory only (ADR xw54); configured mode keeps
    /// them in its configuration.
    foreground_locks: std::collections::BTreeMap<
        curvyo_connector_core::SettingKey,
        curvyo_connector_core::LockEntry,
    >,
    /// The table of the last settings read or write: what `lock --all` locks and "n of m" counts.
    known: curvyo_connector_core::SettingsTable,
    /// The write in flight, split by the locks (ADR xw54).
    write_split: Option<locks::Split>,
    /// The connection that waits for the one points operation in flight (`specs/3q0n` 4c), and
    /// who asked.
    points_waiter: Option<(Sender<Message>, String)>,
    /// The points of the last read or write.
    points_known: curvyo_connector_core::PointsTable,
}

/// One turn of the serial thread: the bytes to write and whether to close the port.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exchange {
    /// Bytes for the port.
    pub write: Vec<u8>,
    /// Close the port and open it again later.
    pub close: bool,
}

/// One machine as all connections share it.
pub struct Hub {
    /// What it shares with the connector and the other machines.
    common: Arc<Common>,
    /// Its lines for the terminal.
    notices: Notices,
    inner: Mutex<Inner>,
    /// How many hold it closed for starts (`connector::Closing`); read under `inner`.
    closing: AtomicUsize,
    started: Instant,
    job_log: JobLog,
    /// The client whose jogs the last `jobs.log` line named; any other line clears it.
    jog_run: Mutex<Option<String>>,
    /// The connection whose held jog runs: only its keep-alives and release count (`specs/3q0n`
    /// S4-C7).
    jog_holder: Mutex<Option<u64>>,
    /// The client name of the input hook that got its token here: it jogs this machine only.
    hook: Mutex<Option<String>>,
    /// `Machines`' entry as last seen, for a moment in which the machine does not answer.
    last_summary: Mutex<Option<MachineSummary>>,
    /// The controller of the start.
    controller: ControllerChoice,
    /// The folder of the machine's files.
    machine: MachineDir,
    /// The connection whose leased frame (a loop, or a powered frame that runs once) runs or
    /// waits, with that frame's id: only it keeps, ends or replaces the frame, and its close is
    /// the frame stop (ADR zc4t decision 3). It holds only while the id is the leased frame's.
    frame_holder: Mutex<Option<(u64, Uuid)>>,
}

/// Why a file of the machine's folder was not taken at the start, for its log.
struct Dropped {
    service: Option<String>,
    machine_config: Option<String>,
    tool_table: Option<String>,
}

impl Inner {
    /// What a machine with the controller `choice` starts with: its jobs `loaded` from `folder`
    /// and the records there.
    fn at_start(
        common: &Common,
        choice: &ControllerChoice,
        folder: &MachineDir,
        loaded: &job_store::Loaded,
    ) -> (Self, Dropped) {
        let mut machine = machine_for(choice, common.start_rule(), false);
        let controller = controller_of(choice, &folder.path);
        if let Some(controller) = controller.as_ref() {
            for event in controller.attach_events() {
                machine.handle(event);
            }
            machine.handle(Event::ControllerConnected);
        }
        let service = crate::service_store::load(&folder.path);
        let (machine_config, config_dropped) = machine_config::start(&folder.path, &mut machine);
        let (tool_table, table_dropped) = tool_table::start(&folder.path);
        machine.restore(loaded.restored.items.clone());
        machine.adopt_blocks(loaded.blocks.clone());
        let inner = Self {
            machine,
            info: controller.as_ref().and_then(|c| c.info()),
            controller,
            subscribers: Vec::new(),
            job_name: String::new(),
            submitted: Vec::new(),
            store: JobStore::new(&folder.path),
            stored_ids: HashSet::new(),
            last_stored: None,
            frozen: false,
            restart_returned: false,
            service: service::ServiceState::new(service.list),
            machine_config,
            tool_table,
            notices: common.notices.of_machine(folder.id),
            pending_write: Vec::new(),
            failure: Failure::new(choice.clone()),
            held_next: None,
            setup: None,
            read_waiters: Vec::new(),
            write_waiter: None,
            write_reason: None,
            fire_waiter: None,
            fire_log: None,
            supervisor: None,
            serial_port: serial_port_of(choice),
            addons: addons::AddonState::default(),
            foreground_locks: std::collections::BTreeMap::new(),
            known: curvyo_connector_core::SettingsTable::default(),
            write_split: None,
            points_waiter: None,
            points_known: curvyo_connector_core::PointsTable::default(),
        };
        let dropped = Dropped {
            service: service.dropped,
            machine_config: config_dropped,
            tool_table: table_dropped,
        };
        (inner, dropped)
    }

    /// Brings the job store in step with the restored jobs. After an `unclean` end the job found
    /// running is written interrupted now, so its end line is written once and the next start does
    /// not find it running again (criterion 119); else what was found is on disk already and
    /// nothing is written until it changes.
    fn settle_store(&mut self, unclean: bool) {
        let texts = self.machine.stored_texts();
        self.stored_ids = texts.into_iter().map(|(id, _)| id).collect();
        if unclean {
            self.sync_store(Duration::ZERO, false);
        } else {
            self.last_stored = Some((self.machine.stored(), Duration::ZERO));
        }
    }
}

impl Hub {
    /// A hub in foreground mode, and the receiver of its terminal notices (one line each).
    #[must_use]
    pub fn new(settings: HubSettings, started: Instant) -> (Self, Receiver<String>) {
        // The server claims the folder first and stops at a failure; a bare hub goes on with a
        // folder that names no machine.
        let machine = machine_dir::claim(&settings.state_dir)
            .unwrap_or_else(|_| machine_dir::unnamed(&settings.state_dir));
        // A bare hub runs jobs, so its folder is there from the start.
        let _ = crate::identity::make_dir(&machine.path);
        let (common, notices) = Common::new(&settings, Devices::default());
        let hub = Self::in_folder(&Arc::new(common), settings.controller, machine, started);
        (hub, notices)
    }

    /// The machine with the controller `choice` whose folder is `folder`, in the mode `common`
    /// has.
    pub(crate) fn in_folder(
        common: &Arc<Common>,
        choice: ControllerChoice,
        folder: MachineDir,
        started: Instant,
    ) -> Self {
        let notices = common.notices.of_machine(folder.id);
        let loaded = job_store::load(&folder.path);
        let (inner, dropped) = Inner::at_start(common, &choice, &folder, &loaded);
        let hub = Self {
            inner: Mutex::new(inner),
            started,
            common: Arc::clone(common),
            notices,
            closing: AtomicUsize::new(0),
            job_log: JobLog::new(&folder.path),
            jog_run: Mutex::new(None),
            jog_holder: Mutex::new(None),
            frame_holder: Mutex::new(None),
            hook: Mutex::new(None),
            last_summary: Mutex::new(None),
            controller: choice,
            machine: folder,
        };
        hub.log_restore(&loaded);
        hub.log_service_restore(dropped.service.as_deref());
        hub.log_machine_config_restore(dropped.machine_config.as_deref());
        hub.log_tool_table_restore(dropped.tool_table.as_deref());
        hub.lock().settle_store(loaded.restored.unclean.is_some());
        // The list of machines has an entry to tell even if this machine should never answer.
        let _ = hub.summary();
        hub
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn at(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.started)
    }

    /// What the machine shares with its connector.
    pub(crate) fn common(&self) -> &Arc<Common> {
        &self.common
    }

    /// The current `Status`.
    #[must_use]
    pub fn status(&self) -> Message {
        let inner = self.lock();
        with_addon_cause(&inner, inner.machine.status())
    }

    /// The current job state.
    #[must_use]
    pub fn state(&self) -> State {
        self.lock().machine.state()
    }

    /// Statuses of every change from now on, and a `Welcome` when the controller changes; drop
    /// the receiver to unsubscribe.
    pub fn subscribe(&self) -> Receiver<Message> {
        let (sender, receiver) = channel();
        self.lock().subscribers.push(sender);
        receiver
    }

    /// A message of a paired client `peer`; the answers for that client alone (statuses go to
    /// everyone subscribed, `GetStatus` is answered directly).
    pub fn handle_message(&self, message: Message, peer: &Peer, now: Instant) -> Vec<Message> {
        self.handle_message_claiming(message, peer, now, None)
    }

    /// [`Hub::handle_message`], then `claim` (a connection and the frame it sent) becomes the
    /// holder of the leased frame when that frame is now leased (`hub/frame_loop.rs`).
    fn handle_message_claiming(
        &self,
        message: Message,
        peer: &Peer,
        now: Instant,
        claim: Option<(u64, Uuid)>,
    ) -> Vec<Message> {
        // A file-source controller refuses motion and, without the adapter, job messages here, so
        // every caller (the session, the simulator, the tests) meets the same gate (S1-C27).
        if let Some(answer) = self.stop_only_answer(&message, now) {
            return vec![answer];
        }
        self.abort_for_held_job(&message, now);
        let mut inner = self.lock();
        // A stale controller is judged before the command, so no command acts on a lost link
        // and no answer shows a dead link as `Running` (G15).
        self.turn(&mut inner, &[], now);
        if message == Message::GetStatus {
            return vec![with_addon_cause(&inner, inner.machine.status())];
        }
        if let Message::Resume { skip_addons } = message
            && let Some(answer) = self.addon_resume(&mut inner, skip_addons, peer)
        {
            return answer;
        }
        if let Message::SetOutput { output, value } = message {
            return match self.switch_output(&mut inner, output, value, peer, now) {
                OutputStart::Done(answers) => answers,
                // a pin's answer belongs to the connection that waits for it (`set_output`)
                OutputStart::Wait(_) => Vec::new(),
            };
        }
        if let Message::SubmitJob { name, .. } = &message
            && inner.machine.exits_after_job()
        {
            let _ = inner.notices.send(format!(
                "Refused {name}: {}",
                curvyo_connector_core::EXITS_AFTER_JOB.to_lowercase()
            ));
        }
        drop(inner);
        if let Some(refused) = self.start_refusal(&message, now) {
            return vec![refused];
        }
        let mut inner = self.lock();
        let mut direct = Vec::new();
        self.apply(
            &mut inner,
            Event::Message(message, peer.clone()),
            now,
            &mut direct,
        );
        if let Some(claim) = claim {
            self.claim_frame(&inner.machine, claim);
        }
        direct
    }

    /// `Unlock` from the client `peer` (G33): `$X` goes to the controller only in `Alarm`; the
    /// answer is the status. Logged in `jobs.log` (G33) and `admin.log` (A18).
    pub fn unlock(&self, peer: &Peer, now: Instant) -> Message {
        let mut inner = self.lock();
        self.turn(&mut inner, &[], now);
        if inner.machine.state() == State::Alarm {
            let client = peer.name.as_str();
            let _ = inner.notices.send(format!("Unlock sent by {client}"));
            let result = LogResult::Unlock(client.to_owned());
            self.append_job_line("", &result, &LogPeople::default());
            self.common.append_admin(client, &AdminEvent::Unlocked);
        }
        self.apply(
            &mut inner,
            Event::Message(Message::Unlock, peer.clone()),
            now,
            &mut Vec::new(),
        );
        inner.machine.status()
    }

    /// A connection that sent the jobs `job_ids` ended: those still being received are dropped,
    /// no other.
    pub fn client_disconnected(&self, job_ids: &[Uuid], now: Instant) {
        let mut inner = self.lock();
        for job_id in job_ids {
            let event = Event::TransferAbandoned { job_id: *job_id };
            self.apply(&mut inner, event, now, &mut Vec::new());
        }
    }

    /// The `JobList` as a connection gets it before its first `Status`.
    #[must_use]
    pub fn job_list(&self) -> Message {
        self.lock().machine.job_list()
    }

    /// A line for the connector's terminal.
    pub fn notice(&self, line: String) {
        let _ = self.notices.send(line);
    }

    /// Before a wipe: everything queued for the job store is on disk and nothing is written after
    /// it, so the deletion is the last word on the directory.
    pub fn freeze_store(&self) {
        let mut inner = self.lock();
        inner.frozen = true;
        inner.store.flush();
    }

    /// The press of the start button on the connector's host; the job's name if it started.
    pub fn local_start(&self, now: Instant) -> Option<String> {
        let mut inner = self.lock();
        if inner.machine.state() != State::AwaitingLocalStart {
            return None;
        }
        let status = inner.machine.status();
        let point = matches!(
            status,
            Message::Status {
                target: Some(_),
                ..
            }
        );
        let homing = matches!(status, Message::Status { job: None, .. });
        let name = if point {
            "Focus point".to_owned()
        } else if homing {
            "Home".to_owned()
        } else {
            inner.job_name.clone()
        };
        self.apply(&mut inner, Event::LocalStartPressed, now, &mut Vec::new());
        if inner.machine.state() == State::AwaitingLocalStart {
            return None;
        }
        let _ = inner.notices.send(format!("Started {name}"));
        Some(name)
    }
}

/// `message` with the add-on pause cause when it is a `Status` of a job paused for a hook
/// (ADR gy9m R6); the session leaves it out for a connection that did not ask for add-ons.
fn with_addon_cause(inner: &Inner, message: Message) -> Message {
    curvyo_connector_core::addon::with_failure(message, inner.addons.pause_cause())
}

/// The streamer's tick period.
pub const TICK: Duration = Duration::from_millis(50);
