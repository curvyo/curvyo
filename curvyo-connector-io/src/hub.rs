//! The state shared by all connections of one connector, under one lock: the job machine, its
//! controller, the mode, the pairing code, the paired clients and the fan-out of status messages.

mod addons;
mod change_rules;
mod cloud;
pub(crate) use change_rules::job_in_hand;
pub use cloud::HandOver;
pub(crate) use frame_loop::is_frame_loop;
mod credentials;
mod exit;
mod fire;
mod fixed;
mod frame_loop;
mod jog_arm;
mod journal;
mod link;
mod linuxcnc;
mod locks;
mod machine_config;
mod motion;
mod notices;
mod owner;
mod pairing;
mod points;
mod service;
mod settings;
mod settings_read;
mod settings_write;
mod setup;
mod stop_only;
mod tool_table;

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ControllerCommand, ControllerInfo, Event, HookDisarmCause, LogLevel, Machine, Message, Options,
    Peer, PointKey, StartRule, State, WriteOutcome,
};
use uuid::Uuid;

use crate::admin_log::{AdminEvent, AdminLog};
use crate::clients::Clients;
use crate::controller::Controller;
use crate::job_log::{JobLog, LogPeople, LogResult};
use crate::job_store::{self, JobStore};
use crate::pairing_code::PairingCodes;
use crate::spki::SpkiHash;

pub use addons::outputs::OutputStart;
pub use credentials::{AuthAnswer, RotateError, Rotation};
use link::{controller_of, serial_port_of};
pub use locks::Origin;
use notices::Notices;
pub use service::wall_now;
pub use settings::{
    ControllerChoice, DuetSettings, FakeSettings, HubSettings, LinuxcncSettings, SerialSettings,
    SmoothieLink, SmoothieSettings, TcpSettings, UsbSettings,
};
pub use settings_read::ReadStart;
pub use settings_read::ReadStart as FireStart;
pub use settings_write::WriteStart;
pub use settings_write::WriteStart as PointsStart;
pub use setup::{ExitReason, HubMode};

/// One authenticated connection as the hub knows it: its client's name and its close flag.
struct SessionEntry {
    name: String,
    close: Weak<AtomicBool>,
}

pub(crate) struct Inner {
    pub(crate) machine: Machine,
    controller: Option<Box<dyn Controller>>,
    info: Option<ControllerInfo>,
    codes: PairingCodes,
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
    /// Bytes the controller produced outside the serial thread's turn.
    pending_write: Vec<u8>,
    mode: HubMode,
    /// Counts the switches out of maintenance mode; a maintenance session closes when it moves.
    epoch: u64,
    sessions: Vec<SessionEntry>,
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
    /// Who configured the connector, from which address (A7).
    configured_by: Option<(String, std::net::IpAddr)>,
    /// The terminal was told that the setup window closed.
    window_told: bool,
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

/// The shared state of one connector.
pub struct Hub {
    inner: Mutex<Inner>,
    started: Instant,
    clients: Clients,
    job_log: JobLog,
    admin_log: AdminLog,
    /// The client whose jogs the last `jobs.log` line named; any other line clears it.
    jog_run: Mutex<Option<String>>,
    /// The connection whose held jog runs: only its keep-alives and release count (`specs/3q0n`
    /// S4-C7).
    jog_holder: Mutex<Option<u64>>,
    /// The connection whose leased frame (a loop, or a powered frame that runs once) runs or
    /// waits, with that frame's id: only it keeps, ends or replaces the frame, and its close is
    /// the frame stop (ADR zc4t decision 3). It holds only while the id is the leased frame's.
    frame_holder: Mutex<Option<(u64, Uuid)>>,
    settings: HubSettings,
    exit: Mutex<Option<Sender<ExitReason>>>,
    /// The folder `ListPorts` reads device names from (`/dev`; the tests give another).
    ports_dir: Mutex<PathBuf>,
    /// The listener's TLS configuration and the key's hash, both replaced by Rotate credentials
    /// (`specs/yccg-cloud` criterion 80).
    tls: Mutex<(Option<std::sync::Arc<rustls::ServerConfig>>, SpkiHash)>,
    /// When a failed log write was last reported on the terminal (J11).
    log_failure_told: Mutex<Option<Instant>>,
    /// Held while a login reads and renews a token or a rotation replaces them, so two logins
    /// at once never both send a successor (`specs/yccg-cloud` criterion 80).
    credentials: Mutex<()>,
    /// The names of the peers that came through the cloud, with their member id in 64 hex, for
    /// `jobs.log`'s `via=cloud` (`specs/yccg-cloud` criterion 93).
    cloud_members: Mutex<std::collections::BTreeMap<String, String>>,
    /// The cloud link as `GetCloud` answers it.
    cloud_view: Mutex<cloud::CloudView>,
    /// Keyring entries handed over by apps, for the link thread (§d.2.5).
    cloud_learn: Mutex<Vec<Vec<Vec<u8>>>>,
    /// The keyring entries the cloud link holds of the machine room (§d.2.7).
    cloud_known: Mutex<cloud::Known>,
    /// The cloud link's runtime in configured mode (`cloud::start`).
    pub(crate) cloud_runtime: Mutex<Option<crate::cloud::runtime::Runtime>>,
}

/// A refused owner or setup call: the code and the sentence of its `Error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The code.
    pub code: curvyo_connector_core::ErrorCode,
    /// The sentence.
    pub text: String,
}

impl Refused {
    /// The refusal in the access table's fixed words.
    #[must_use]
    pub fn fixed(code: curvyo_connector_core::ErrorCode) -> Self {
        match curvyo_connector_core::refusal(code) {
            Message::Error { code, message } => Self {
                code,
                text: message,
            },
            _ => Self {
                code,
                text: String::new(),
            },
        }
    }

    /// The `Error` message.
    #[must_use]
    pub fn message(self) -> Message {
        Message::Error {
            code: self.code,
            message: self.text,
        }
    }
}

/// The machine for a controller choice: a serial controller confirms Pause, Resume and Stop.
fn machine_for(choice: &ControllerChoice, start_rule: StartRule, require_home: bool) -> Machine {
    use curvyo_connector_core::{Dialect, JobMode};
    let options = Options { start_rule };
    let mut machine = match choice {
        ControllerChoice::Serial(serial) => {
            let machine = Machine::confirming(options);
            match (serial.cutter, serial.spindle) {
                (Some(_), _) => machine.speaking(Dialect::Hpgl, None),
                (None, true) => machine.speaking(Dialect::Gcode, Some(JobMode::Spindle)),
                (None, false) => machine,
            }
        }
        ControllerChoice::Tcp(tcp) if tcp.spindle => {
            Machine::confirming(options).speaking(Dialect::Gcode, Some(JobMode::Spindle))
        }
        ControllerChoice::Tcp(_) => Machine::confirming(options),
        ControllerChoice::Linuxcnc(_) => Machine::confirming(options)
            .speaking(Dialect::Gcode, Some(JobMode::Spindle))
            .of_family(curvyo_connector_core::canonical::Family::LinuxCnc),
        ControllerChoice::Smoothie(_) => Machine::confirming(options)
            .speaking(Dialect::Gcode, Some(JobMode::Spindle))
            .of_family(curvyo_connector_core::canonical::Family::Smoothie),
        ControllerChoice::Duet(_) => Machine::confirming(options)
            .speaking(Dialect::Gcode, Some(JobMode::Spindle))
            .of_family(curvyo_connector_core::canonical::Family::Duet),
        ControllerChoice::Usb(_) => Machine::confirming(options).speaking(Dialect::Gpgl, None),
        _ => Machine::new(options),
    };
    machine.set_require_home(require_home);
    machine
}

impl Hub {
    /// A hub in foreground mode, and the receiver of its terminal notices (one line each).
    #[must_use]
    // One field initialiser per line of the hub's state (the lint counts 101 lines): split
    // into helpers it would only move the struct literal, so the allow stays (`specs/0140` PR).
    #[allow(clippy::too_many_lines)]
    pub fn new(settings: HubSettings, started: Instant) -> (Self, Receiver<String>) {
        let (notices, receiver) = channel();
        let rule = if settings.require_local_start {
            StartRule::LocalPress
        } else {
            StartRule::Immediate
        };
        let mut machine = machine_for(&settings.controller, rule, false);
        let controller = controller_of(
            &settings.controller,
            &settings.state_dir,
            &settings.connector_name,
        );
        if let Some(controller) = controller.as_ref() {
            for event in controller.attach_events() {
                machine.handle(event);
            }
            machine.handle(Event::ControllerConnected);
        }
        let info = controller.as_ref().and_then(|c| c.info());
        let settings_spki = settings.spki;
        let loaded = job_store::load(&settings.state_dir);
        let service = crate::service_store::load(&settings.state_dir);
        let (machine_config, config_dropped) =
            machine_config::start(&settings.state_dir, &mut machine);
        let (tool_table, table_dropped) = tool_table::start(&settings.state_dir);
        machine.restore(loaded.restored.items.clone());
        machine.adopt_blocks(loaded.blocks.clone());
        let hub = Self {
            inner: Mutex::new(Inner {
                machine,
                controller,
                info,
                codes: PairingCodes::default(),
                subscribers: Vec::new(),
                job_name: String::new(),
                submitted: Vec::new(),
                store: JobStore::new(&settings.state_dir),
                stored_ids: HashSet::new(),
                last_stored: None,
                frozen: false,
                restart_returned: false,
                service: service::ServiceState::new(service.list),
                machine_config,
                tool_table,
                notices: Notices::new(notices),
                pending_write: Vec::new(),
                mode: HubMode::Foreground,
                epoch: 0,
                sessions: Vec::new(),
                read_waiters: Vec::new(),
                write_waiter: None,
                write_reason: None,
                fire_waiter: None,
                fire_log: None,
                supervisor: None,
                configured_by: None,
                window_told: false,
                serial_port: serial_port_of(&settings.controller),
                addons: addons::AddonState::default(),
                foreground_locks: std::collections::BTreeMap::new(),
                known: curvyo_connector_core::SettingsTable::default(),
                write_split: None,
                points_waiter: None,
                points_known: curvyo_connector_core::PointsTable::default(),
            }),
            started,
            clients: Clients::new(&settings.state_dir),
            job_log: JobLog::new(&settings.state_dir),
            admin_log: AdminLog::new(&settings.state_dir),
            jog_run: Mutex::new(None),
            jog_holder: Mutex::new(None),
            frame_holder: Mutex::new(None),
            settings,
            exit: Mutex::new(None),
            ports_dir: Mutex::new(PathBuf::from("/dev")),
            tls: Mutex::new((None, settings_spki)),
            log_failure_told: Mutex::new(None),
            credentials: Mutex::new(()),
            cloud_members: Mutex::new(std::collections::BTreeMap::new()),
            cloud_view: Mutex::new(cloud::CloudView::default()),
            cloud_learn: Mutex::new(Vec::new()),
            cloud_known: Mutex::new((std::collections::BTreeSet::new(), Vec::new())),
            cloud_runtime: Mutex::new(None),
        };
        // Tokens of a connector before slice d carry no issue date: they get this first start's
        // (criterion 80 iv).
        let _ = hub.clients.upgrade(time::OffsetDateTime::now_utc());
        hub.log_restore(&loaded);
        hub.log_service_restore(service.dropped.as_deref());
        hub.log_machine_config_restore(config_dropped.as_deref());
        hub.log_tool_table_restore(table_dropped.as_deref());
        {
            let mut inner = hub.lock();
            inner.stored_ids = inner
                .machine
                .stored_texts()
                .into_iter()
                .map(|(id, _)| id)
                .collect();
            if loaded.restored.unclean.is_some() {
                // The job found running is written interrupted now, so its end line is written
                // once and the next start does not find it running again (criterion 119).
                inner.sync_store(Duration::ZERO, false);
            } else {
                // What a restart found is on disk already; nothing is written until it changes.
                inner.last_stored = Some((inner.machine.stored(), Duration::ZERO));
            }
        }
        (hub, receiver)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn at(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.started)
    }

    /// Hash of the connector's key.
    #[must_use]
    pub fn spki(&self) -> SpkiHash {
        self.tls.lock().unwrap_or_else(PoisonError::into_inner).1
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
            self.append_job_line(&inner, "", &result, &LogPeople::default());
            self.append_admin(&inner, client, &AdminEvent::Unlocked);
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

    /// A line of level `debug` for the connector's terminal (a connection, an exchange).
    pub fn debug_notice(&self, line: String) {
        let _ = self.lock().notices.send_at(LogLevel::Debug, line);
    }

    /// A line for the connector's terminal.
    pub fn notice(&self, line: String) {
        let _ = self.lock().notices.send(line);
    }

    /// Before a wipe: everything queued for the job store is on disk and nothing is written after
    /// it, so the deletion is the last word on the directory.
    pub fn freeze_store(&self) {
        let mut inner = self.lock();
        inner.frozen = true;
        inner.store.flush();
    }

    /// Ends the terminal's notices: the receiver reads what was sent, then its end.
    pub fn close_notices(&self) {
        self.lock().notices.close();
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

    /// Applies `event` and every event the controller answers its commands with, in order.
    fn apply(&self, inner: &mut Inner, event: Event, now: Instant, direct: &mut Vec<Message>) {
        let at = self.at(now);
        let mut queue = VecDeque::from([event]);
        while let Some(event) = queue.pop_front() {
            let Some(event) = self.finish_operation(inner, event) else {
                continue;
            };
            if let Event::LineAdded { line } = &event {
                // The one line the connector adds to a job (`specs/0161` 99, adrs CN41).
                let name = inner.job_name.clone();
                self.append_job_line(
                    inner,
                    &name,
                    &LogResult::Added(line.clone()),
                    &LogPeople::default(),
                );
                let _ = inner.notices.send(format!("Job {name}: added line {line}"));
            }
            if let Event::Message(Message::SubmitJob { job_id, name, .. }, _) = &event {
                inner.submitted.retain(|(id, _)| id != job_id);
                inner.submitted.push((*job_id, name.clone()));
                if inner.submitted.len() > 64 {
                    inner.submitted.remove(0);
                }
            }

            let before = inner.machine.state();
            let people = inner.machine.people().cloned();
            let sender = match &event {
                Event::Message(_, peer) => Some(peer.name.clone()),
                _ => None,
            };
            inner.service_event(&event, at);
            let output = inner.machine.handle(event);
            for command in &output.commands {
                inner.service_start(command);
                if let ControllerCommand::StartAt { from_line, .. } = command {
                    inner.addons.restart_from = Some(*from_line);
                }
                if matches!(command, ControllerCommand::Start { .. }) {
                    inner.job_name = inner
                        .machine
                        .held_job()
                        .map(|j| j.name.clone())
                        .unwrap_or_default();
                }
                if matches!(command, ControllerCommand::Pulse { .. }) {
                    self.log_pulse(inner);
                }
                let is_frame = matches!(command, ControllerCommand::Frame { .. });
                if is_frame {
                    let client = (output.confirmed.as_ref())
                        .map(|c| c.requested_by.clone())
                        .or_else(|| sender.clone())
                        .unwrap_or_default();
                    self.log_frame(inner, &client);
                }
                let job = if is_frame || matches!(command, ControllerCommand::FrameLap { .. }) {
                    inner.machine.frame_job()
                } else {
                    inner.machine.held_job()
                };
                let locked_points: Vec<PointKey> = inner
                    .locks()
                    .keys()
                    .filter_map(|k| k.as_str().parse().ok())
                    .collect();
                if let Some(controller) = inner.controller.as_mut() {
                    controller.set_locked_points(locked_points);
                    // Its bytes go out with the next turn of the serial thread.
                    queue.extend(controller.command(command, job, at));
                }
            }
            if let Some(confirmation) = &output.confirmed {
                self.log_confirmation(inner, confirmation);
            }
            for log in &output.list_log {
                self.log_list_change(inner, log);
            }
            for line in &output.change_log {
                self.log_change_confirm(inner, line);
            }
            // A disarm the connector took by itself; the caller of `jog_arm` writes its own.
            if let Some(cause) = output.disarmed.filter(|c| *c != HookDisarmCause::Command) {
                let event = AdminEvent::JogDisarmed {
                    cause: cause.word().to_owned(),
                };
                self.append_admin(inner, "connector", &event);
            }
            for message in output.messages {
                self.route(inner, message, direct);
            }
            self.log_outcome(inner, before, people);
            inner.service_observe(before, at);
            if let Some(next) = output.follow_up {
                queue.push_front(next);
            }
            inner.sync_store(at, false);
        }
    }

    /// The end of a settings write or read or of a points operation goes to the connection that
    /// waits for it and the job machine never sees it; any other event comes back.
    fn finish_operation(&self, inner: &mut Inner, event: Event) -> Option<Event> {
        match event {
            Event::SettingsWritten { .. }
            | Event::FileSettingsWritten { .. }
            | Event::FileSettingLogged { .. }
            | Event::SettingLogged { .. }
            | Event::SettingsWriteFailed { .. } => self.finish_write(inner, event),
            Event::SettingsRead(..)
            | Event::FileSettingsRead { .. }
            | Event::SettingsNotRead(_)
            | Event::SettingsNotAvailable
            | Event::SettingsRefused(_) => Self::finish_read(inner, event),
            Event::PointsDone {
                outcome: WriteOutcome::Written,
                ref line,
                ..
            } => {
                // The machine learns of a written point, so a Z write counts for a new tool and
                // the list is announced (adrs X7).
                let written = Event::PointWritten { line: line.clone() };
                self.finish_points(inner, event);
                return Some(written);
            }
            Event::PinAnswered { .. } => self.finish_pin(inner, event),
            Event::PointsRead(_)
            | Event::PointsNotRead(_)
            | Event::PointsRefused(_)
            | Event::PointsDone { .. } => self.finish_points(inner, event),
            other => return Some(other),
        }
        None
    }

    fn route(&self, inner: &mut Inner, message: Message, direct: &mut Vec<Message>) {
        let message = with_addon_cause(inner, message);
        match message {
            Message::Status { .. } | Message::JobList { .. } => inner
                .subscribers
                .retain(|s| s.send(message.clone()).is_ok()),
            Message::JobAccepted { .. } => {
                inner.job_name = inner
                    .machine
                    .held_job()
                    .map(|j| j.name.clone())
                    .unwrap_or_default();
                direct.push(message);
            }
            Message::JobRejected {
                job_id,
                reason,
                detail,
            } => {
                self.log_rejection(inner, job_id, reason);
                direct.push(Message::JobRejected {
                    job_id,
                    reason,
                    detail,
                });
            }
            Message::FireEnded { ref outcome } => {
                // One `admin.log` line per step that fired: a refusal wrote nothing.
                let fired = !matches!(outcome, curvyo_connector_core::FireOutcome::Refused { .. });
                if let Some((by, event)) = inner.fire_log.take()
                    && fired
                {
                    self.append_admin(inner, &by, &event);
                }
                direct.extend(Self::route_fire_ended(inner, message));
            }
            Message::Probed { .. }
            | Message::Error {
                code: curvyo_connector_core::ErrorCode::ProbeClosed,
                ..
            } => direct.extend(Self::route_fire_ended(inner, message)),
            other => direct.push(other),
        }
    }
}

/// `message` with the add-on pause cause when it is a `Status` of a job paused for a hook
/// (ADR gy9m R6); the session leaves it out for a connection that did not ask for add-ons.
fn with_addon_cause(inner: &Inner, message: Message) -> Message {
    curvyo_connector_core::addon::with_failure(message, inner.addons.pause_cause())
}

/// The streamer's tick period.
pub const TICK: Duration = Duration::from_millis(50);
