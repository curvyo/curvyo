//! The job state machine of one connector: events in, new state and messages out, no clock.

mod arrival;
mod canonical;
mod change;
mod confirm;
mod controls;
mod entry_plan;
mod event;
mod fire;
mod focus;
mod frame;
mod frame_loop;
mod home;
mod hook_arm;
mod interrupt;
mod job_map;
mod jog;
mod list;
mod move_path;
mod on_message;
mod probe;
mod references;
mod restart;
mod restart_run;
mod settings_read;
mod settings_write;
mod status;
mod store;
mod tool;
mod workpiece;
mod zero;

pub use confirm::{Confirmation, Confirms, Peer, People, StartRule};
pub use event::{ControllerCommand, Event};
pub use frame_loop::FRAME_LOOP_LEASE;
pub use hook_arm::HookDisarmCause;
pub use list::{EntryKind, ListLog};
pub use tool::ToolLog;
pub use workpiece::{ConfirmLog, PairLog, PointSource, ReferenceLog};

use std::time::Duration;

use uuid::Uuid;

use crate::assembly::{Assembly, Job, JobShape};
pub(crate) use crate::count::count;
use crate::job_list::{JobList, ToolLength};
use crate::jog::TravelBox;
use crate::message::{
    Dialect, ErrorCode, InterruptCause, JobKind, JobMode, Message, Progress, RejectReason, State,
};
use crate::millimetres::Millimetres;
use crate::turn::Rigid;
use entry_plan::Plan;
use focus::FocusRun;
use frame::FrameRun;
use jog::JogRun;
use list::Transfer;

/// Settings of the machine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// Who has to agree before a `Start` runs (architect addendum D5).
    pub start_rule: StartRule,
}

/// The result of one event.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Output {
    /// Messages for the app, in order.
    pub messages: Vec<Message>,
    /// Commands for the controller, in order.
    pub commands: Vec<ControllerCommand>,
    /// A start or resume that waited ran: who asked and who agreed, for `admin.log`.
    pub confirmed: Option<Confirmation>,
    /// Changes of the job list that `admin.log` records.
    pub list_log: Vec<ListLog>,
    /// An event the caller applies next, with the same rules as any other (the chain).
    pub follow_up: Option<Event>,
    /// The input hook was disarmed by this event, and why (`admin.log`).
    pub disarmed: Option<HookDisarmCause>,
    /// Lines for `admin.log`: a tool-change row an owner confirmed (`specs/3q0n` S7-C20).
    pub change_log: Vec<String>,
}

/// What `AwaitingLocalStart` waits to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Waiting {
    /// The held job.
    Start,
    /// The paused job's resume (owner rule only).
    Resume,
    /// A homing cycle (`specs/0118` M5).
    Home,
    /// A member's frame (`specs/0118` 2b, adrs F5); the frame is in its own slot.
    Frame,
    /// A go to point under `--require-local-start` (`specs/0118` 12, adrs P3); its target and
    /// pulse are in the focus slot.
    Point,
    /// A restart from a line (`specs/0118` 2e, adrs R8).
    Restart,
}

#[derive(Debug, Clone)]
struct Held {
    job: Job,
    sha256: String,
    lines: u32,
    line: u32,
    elapsed_ms: u64,
    people: People,
    /// A restart from a line: the line it began at.
    from_line: Option<u32>,
    /// The work offset's X and Y when the job first started (`specs/x0k2-continue-job` X11).
    run_offset: Option<[Millimetres; 2]>,
    /// How the workpiece moved, when a continue shifted the job's lines.
    turn: Option<Rigid>,
    /// The two reference points set by hand before the first Start (adrs X15).
    references: crate::job_list::HandPoints,
    /// The job as it is streamed when a continue shifted its lines; `job` stays the text the
    /// owner sent, which the list stores.
    sent: Option<workpiece::Moved>,
    /// The sensor length a continue wrote at its Start (`specs/x0k2-continue-job` adrs X7).
    length: Option<crate::job_list::ToolLength>,
}

/// The state of one connector and the one job it holds.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // independent flags of the job machine, each read on its own
pub struct Machine {
    options: Options,
    /// The controller's dialect and, for G-code, its mode: what a job must match.
    speaks: (Dialect, Option<JobMode>),
    /// Pause, Resume and Stop wait for the controller's `Held`, `Resumed` and `Stopped`.
    confirm: bool,
    state: State,
    assembly: Option<Assembly>,
    held: Option<Held>,
    /// The frame that arrives, waits or runs, beside the held job (`specs/0118` 2b).
    frame: Option<FrameRun>,
    /// The go to point that waits, moves or pulses (`specs/0118` 2d).
    focus: Option<FocusRun>,
    position: Option<[Millimetres; 3]>,
    alarm: Option<String>,
    /// The sentence that explains the state.
    detail: Option<String>,
    /// The detail names a lost job and stays through the reconnect until the next job state.
    sticky: bool,
    /// A controller state outside the job's states.
    word: Option<String>,
    /// A stop was sent and waits for the controller.
    stop_pending: bool,
    /// A pause was taken and waits for the controller's first moment to hold (`specs/0133`).
    pause_pending: bool,
    /// The pending pause waits for the controller to drain, not for homing.
    pause_drains: bool,
    /// The controller's laser mode is off: `SubmitJob` is refused.
    laser_off: bool,
    /// The controller's laser mode is unknown: `SubmitJob` is refused.
    laser_unknown: bool,
    /// The controller reported its laser mode (only GRBL does): with `laser_off` and
    /// `laser_unknown` false it is known on, the condition of frame power (`specs/0140` 2).
    laser_read: bool,
    /// The controller's `$30`, for the frame power cap; `None` until reported and after a loss.
    s_max: Option<u32>,
    /// What `AwaitingLocalStart` waits to start.
    waiting: Waiting,
    /// The state a homing or a jog started from (`Idle`, `Ready`, `Done` or `Alarm`), and returns to.
    motion_from: State,
    /// The controller has been homed since it was identified (`specs/0118` 13).
    homed: bool,
    /// A job's `Start` and a restart from a line need `homed` (`specs/0169` 19).
    require_home: bool,
    /// The jog the controller runs.
    jog: Option<JogRun>,
    /// The last `Clock` of the caller, for the jog's dead-man.
    now: Duration,
    /// The head's machine position and the work offset, as the controller reported them.
    mpos: Option<[Millimetres; 3]>,
    wco: Option<[Millimetres; 3]>,
    /// The box the controller's travel allows, as the controller named it.
    travel: Option<TravelBox>,
    /// The tool `LinuxCNC` says is in the spindle.
    tool_in_spindle: Option<i64>,
    /// `$22` as the controller last said, when it did.
    homing_on: Option<bool>,
    /// Who pressed the start or resume that waits in `AwaitingLocalStart`.
    requester: Option<String>,
    /// Who sent the job being received.
    sender: String,
    /// The jobs behind the current one.
    list: JobList,
    /// Jobs for the list whose chunks are still arriving.
    transfers: Vec<Transfer>,
    /// "Chain stopped: `<state>`" until the next start.
    note: Option<String>,
    /// The last `JobList` pushed.
    last_list: Option<Message>,
    /// GRBL's planner blocks, for the restart line (`specs/0118` 39).
    planner: u32,
    /// The restart each interrupted entry offers.
    plans: Vec<Plan>,
    /// A restart that has not reached its line: the entry it returns to the list.
    back: Option<crate::job_list::Item>,
    /// The restart moves the head to its line.
    entering: bool,
    /// Counts the breaks of trust in the position (reset, alarm, loss, reconnect).
    breaks: u64,
    /// Entries a Stop interrupted, with the break count then (`specs/0118` adrs R4, Frage 390 C).
    unbroken: Vec<(Uuid, u64)>,
    /// Interrupted entries `restore` brought back whose position the first machine position after
    /// the connect still has to prove (`specs/x0k2-continue-job` adrs X8).
    restored: Vec<Uuid>,
    /// The job holds at a tool change's `M0`: its comment (`specs/0161` 99, adrs CN41).
    change_hold: Option<String>,
    /// The input hook's arm (ADR 2sak): who armed it and its idle clock; never persisted.
    hook_arm: Option<hook_arm::HookArm>,
    /// The tool-change plans by job id: of the held job, of jobs waiting in the list and of
    /// interrupted ones (`specs/3q0n` S7, ADR bnmk); a plan goes with its job.
    change_plans: std::collections::BTreeMap<Uuid, crate::change_guide::ChangePlan>,
    /// The job maps by job id, kept like the change plans (`specs/x0k2-continue-job` adrs X1).
    job_maps: std::collections::BTreeMap<Uuid, crate::job_map::JobMap>,
    /// The guide of the running job: one per run, from its plan.
    guide: Option<crate::change_guide::Guide>,
    /// Where the last change ended, from the guide that ended it (S9-C19).
    stopped_at: Option<crate::change_guide::StopRecord>,
    /// The reference Z and offset of the last guide that ended, until the next one begins.
    ended_length: Option<ToolLength>,
    /// The Z write or contact since the last stop (adrs X7).
    measure: tool::Measure,
    /// A first termination signal arrived: no new job starts, run next waits, the running job
    /// goes on (`specs/yccg-cloud` criterion 124 a).
    exit_after_job: bool,
    /// Who sent the Stop of the running job, as the job log names it (criterion 119).
    stopped_by: Option<String>,
    /// The connector stops the running job to exit, and why (a second signal, criterion 124 b):
    /// the stored list and the interrupted entry carry it.
    exit_stop: Option<InterruptCause>,
    /// The ids of the last [`SEEN_JOBS`] jobs that arrived whole in this process
    /// (`specs/yccg-cloud` criterion 72): a replayed `SubmitJob` of one is `Busy`, whatever became
    /// of it; a refused announcement is not remembered, so its retry under the same id works.
    seen: std::collections::VecDeque<Uuid>,
    /// What the controller said it is, once it took canonical jobs (`specs/bkdk` S1-C20).
    canonical: Option<crate::canonical::CanonicalFacts>,
    /// The stored machine config is of a format this connector cannot read: a canonical job is
    /// refused (`specs/bkdk` S1b-C6), a dialect-text job is still taken.
    config_newer: bool,
    /// The stored machine config cannot be read by this connector although its format is not
    /// newer (a key it does not know): a canonical job is refused (`specs/bkdk` S1b-C23), never
    /// translated with another dialect.
    config_unreadable: bool,
    /// The connector's own add-ons, id and whether it takes flow steps (a laser job's air marker
    /// must name one, S1b-C10).
    addons: Vec<(String, bool)>,
    /// The add-ons whose hook cannot run, with the cause the `Addons` list gives (`missing`,
    /// `not-root-owned`, `writable`, `not-executable`): a job that switches a hook output on one
    /// is refused (`specs/bkdk` S2-C6). A failed last call is not listed.
    unavailable: Vec<(String, String)>,
    /// The machine config the connector holds and its `base`, when it holds one it can read
    /// (`specs/bkdk` S1b-C9 to S1b-C12): a canonical job is translated with it when it is taken.
    config_held: Option<crate::canonical::StoredConfig>,
    /// The tool table of the `SubmitJob` being handled, for the assembly it starts.
    announced_tools: Vec<crate::message::JobTool>,
    /// The pause is the controller's wait for a tool change, not an operator's pause.
    tool_wait: bool,
    /// The controller family whose words the restart rebuild reads (ADR 3vpj decision 8).
    family: crate::canonical::Family,
    /// The block table of every canonical job the connector holds, by job id, kept like the maps
    /// and plans (ADR 3vpj decision 4).
    blocks: std::collections::BTreeMap<Uuid, std::sync::Arc<crate::canonical::Blocks>>,
}

/// How many arrived job ids the machine remembers.
const SEEN_JOBS: usize = 4_096;

/// The job log's and the status's name for the connector's own terminal as the stopper.
pub const TERMINAL_NAME: &str = "terminal";

/// The refusal of a new job or start after a first termination signal (criterion 124 a).
pub const EXITS_AFTER_JOB: &str = "The connector exits after this job";

/// Controller states in which no job may start (`specs/0127` G4): the door, check mode, sleep.
const BUSY_WORDS: [&str; 3] = ["Door", "Check", "Sleep"];

impl Machine {
    /// A connector without a controller whose Pause, Resume and Stop take effect at once.
    #[must_use]
    pub fn new(options: Options) -> Self {
        Self {
            options,
            speaks: (Dialect::Gcode, Some(JobMode::Laser)),
            confirm: false,
            state: State::NoController,
            assembly: None,
            held: None,
            frame: None,
            focus: None,
            position: None,
            alarm: None,
            detail: None,
            sticky: false,
            word: None,
            stop_pending: false,
            pause_pending: false,
            pause_drains: false,
            laser_off: false,
            laser_unknown: false,
            laser_read: false,
            s_max: None,
            waiting: Waiting::Start,
            motion_from: State::Idle,
            homed: false,
            require_home: false,
            jog: None,
            now: Duration::ZERO,
            mpos: None,
            wco: None,
            travel: None,
            tool_in_spindle: None,
            homing_on: None,
            requester: None,
            sender: String::new(),
            list: JobList::default(),
            transfers: Vec::new(),
            note: None,
            last_list: None,
            planner: crate::restart::PLANNER_BLOCKS,
            plans: Vec::new(),
            back: None,
            entering: false,
            breaks: 0,
            unbroken: Vec::new(),
            restored: Vec::new(),
            change_hold: None,
            hook_arm: None,
            change_plans: std::collections::BTreeMap::new(),
            job_maps: std::collections::BTreeMap::new(),
            guide: None,
            stopped_at: None,
            ended_length: None,
            measure: tool::Measure::default(),
            exit_after_job: false,
            stopped_by: None,
            exit_stop: None,
            seen: std::collections::VecDeque::new(),
            canonical: None,
            config_newer: false,
            config_unreadable: false,
            addons: Vec::new(),
            unavailable: Vec::new(),
            config_held: None,
            announced_tools: Vec::new(),
            family: crate::canonical::Family::Grbl,
            tool_wait: false,
            blocks: std::collections::BTreeMap::new(),
        }
    }

    /// The connector is about to stop the running job to exit for `cause` (criterion 124 b): the
    /// list written next and the interrupted entry carry it, so the next start does not find the
    /// job ended uncleanly.
    pub fn mark_exit_stop(&mut self, cause: InterruptCause) {
        self.exit_stop = Some(cause);
    }

    /// Why the connector stops the running job to exit, after [`Machine::mark_exit_stop`].
    #[must_use]
    pub fn exit_stop(&self) -> Option<InterruptCause> {
        self.exit_stop
    }

    /// A first termination signal arrived (criterion 124 a): from now on `SubmitJob`, `Start`,
    /// a restart and a continue are refused with [`EXITS_AFTER_JOB`] and run next does not run;
    /// Pause, Resume, Stop and status work as before. The status shows it.
    pub fn exit_after_job(&mut self) -> Output {
        self.exit_after_job = true;
        let mut out = Output::default();
        out.messages.push(self.status());
        out
    }

    /// Whether [`Machine::exit_after_job`] was called.
    #[must_use]
    pub fn exits_after_job(&self) -> bool {
        self.exit_after_job
    }

    /// A connector whose Pause, Resume and Stop take effect only when the controller confirms
    /// them (`Held`, `Resumed`, `Stopped`), as a real machine needs (`specs/0127` G10 to G12).
    #[must_use]
    pub fn confirming(options: Options) -> Self {
        Self {
            confirm: true,
            ..Self::new(options)
        }
    }

    /// The machine for a controller of `dialect` and, for G-code, `mode` (a new machine speaks
    /// G-code for a laser): jobs of another dialect or mode are refused (`specs/0159` 95).
    #[must_use]
    pub fn speaking(self, dialect: Dialect, mode: Option<JobMode>) -> Self {
        Self {
            speaks: (dialect, mode),
            ..self
        }
    }

    /// The machine of a controller of `family`: its restart rebuild reads that family's words.
    #[must_use]
    pub fn of_family(self, family: crate::canonical::Family) -> Self {
        Self { family, ..self }
    }

    /// Whether a job's `Start` and a restart from a line wait for a homed controller.
    pub fn set_require_home(&mut self, on: bool) {
        self.require_home = on;
    }

    /// The controller family this machine was built for.
    #[must_use]
    pub fn family(&self) -> crate::canonical::Family {
        self.family
    }

    /// Whether `require_home` is set for a controller that never reports a homed state, so the
    /// rule cannot be met and is not applied (S3j-C1); the hub says so each time it builds the
    /// machine (at config load and on each applied config).
    #[must_use]
    pub fn require_home_is_inert(&self) -> bool {
        self.require_home && !crate::canonical::row(self.family).reports_homed
    }

    /// Refuses with `HomeRequired` when the configuration asks for a homed machine and the
    /// controller has not been homed since it was identified; true when it refused.
    fn refuses_unhomed(&self, out: &mut Output) -> bool {
        // a controller that never reports a homed flag cannot meet the rule (S3j-C1)
        let needs = self.require_home && crate::canonical::row(self.family).reports_homed;
        let refuse = (needs || self.plan_needs_home()) && !self.homed;
        if refuse {
            Self::error(out, ErrorCode::HomeRequired, "Home the machine first");
        }
        refuse
    }

    /// The current state.
    #[must_use]
    pub fn state(&self) -> State {
        self.state
    }

    /// The assembled job as it is streamed (shifted lines included), from `Ready` until it is replaced or discarded.
    #[must_use]
    pub fn held_job(&self) -> Option<&Job> {
        self.held
            .as_ref()
            .map(|h| h.sent.as_ref().map_or(&h.job, |m| &m.job))
    }

    /// Applies one event.
    pub fn handle(&mut self, event: Event) -> Output {
        let mut out = Output::default();
        if self.before_line(&event, &mut out) {
            self.sync_measure();
            self.announce_list(&mut out);
            return out;
        }
        match event {
            Event::Message(message, peer) => {
                self.on_message(message, &peer, &mut out);
                self.note_motion(&mut out);
            }
            Event::ClientDisconnected => {
                if self.state == State::Receiving {
                    self.discard();
                    self.set(State::Idle, &mut out);
                }
            }
            Event::Clock(now) => self.on_clock(now, &mut out),
            Event::FrameLoopGone => self.frame_loop_gone(&mut out),
            Event::HookArm { by } => self.arm_hook(by, &mut out),
            Event::HookDisarm(cause) => self.disarm_hook(cause, &mut out),
            Event::TransferAbandoned { job_id } => self.abandon(job_id, &mut out),
            Event::RunNext { job_id } => self.run_next(job_id, &mut out),
            Event::ControllerFacts(facts) => {
                self.s_max = facts.s_max;
                self.canonical = Some(facts);
            }
            Event::Planner { blocks } => {
                if blocks > 0 && blocks != self.planner {
                    self.planner = blocks;
                    self.plan_all();
                }
            }
            other => self.on_controller(other, &mut out),
        }
        self.sync_measure();
        self.announce_list(&mut out);
        out
    }

    /// Enters `state`; a detail stays only when it names a lost job and the state is
    /// `NoController` or `Idle` (the reconnect).
    fn set(&mut self, state: State, out: &mut Output) {
        let keep = self.sticky && matches!(state, State::NoController | State::Idle);
        if !keep {
            self.detail = None;
            self.sticky = false;
        }
        self.enter(state, out);
    }

    /// Enters `state` with `detail`.
    fn set_with(&mut self, state: State, detail: String, sticky: bool, out: &mut Output) {
        self.detail = Some(detail);
        self.sticky = sticky;
        self.enter(state, out);
    }

    fn enter(&mut self, state: State, out: &mut Output) {
        if !matches!(
            state,
            State::Running
                | State::Paused
                | State::Homing
                | State::Jogging
                | State::Framing
                | State::Focusing
                | State::Pulsing
        ) {
            self.stop_pending = false;
        }
        if state != State::Jogging {
            self.jog = None;
        }
        if state != State::Paused {
            self.tool_wait = false;
        }
        // A job that runs, a Hold, an alarm, a lost controller or a start that waits at the machine
        // end the arm; the jog's own states do not, and neither does the tool change's hold, where
        // the app's devices jog too (`change_hold` is set before the state is).
        let ends_arm = match state {
            State::Running | State::Alarm | State::NoController | State::AwaitingLocalStart => true,
            State::Paused => self.change_hold.is_none(),
            _ => false,
        };
        if ends_arm {
            self.disarm_hook(HookDisarmCause::State, out);
        }
        // A jog or Home of a tool change's hold keeps it; any other state ends it (CN41).
        let home_waits = state == State::AwaitingLocalStart && self.waiting == Waiting::Home;
        if !matches!(state, State::Paused | State::Jogging | State::Homing) && !home_waits {
            self.change_hold = None;
        }
        let point_waits = state == State::AwaitingLocalStart && self.waiting == Waiting::Point;
        if !matches!(state, State::Focusing | State::Pulsing) && !point_waits {
            self.finish_fire(None, state, out);
            self.focus = None;
        }
        self.pause_pending &= state == State::Running;
        if matches!(
            state,
            State::Idle
                | State::Ready
                | State::Receiving
                | State::Alarm
                | State::NoController
                | State::Done { .. }
        ) {
            self.end_guide();
        }
        self.state = state;
        self.prune_plans();
        out.messages.push(self.status());
    }

    fn error(out: &mut Output, code: ErrorCode, message: &str) {
        out.messages.push(Message::Error {
            code,
            message: message.to_owned(),
        });
    }

    fn wrong_state(out: &mut Output) {
        Self::error(
            out,
            ErrorCode::WrongState,
            "This does not fit the current state.",
        );
    }

    fn discard(&mut self) {
        self.assembly = None;
        self.held = None;
        self.prune_plans();
        self.guide = None;
        self.stopped_at = None;
        self.frame = None;
        self.focus = None;
        self.requester = None;
    }
}
