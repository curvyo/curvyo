// The texts and rules of the connector's controls (`specs/0064-machine-connector` UX notes §3 to
// §9; since `specs/0118` the job buttons live in the Machine controls footer): what each answer of
// the host says, which job buttons apply in which state, and the number formats. Pure, so the
// tests load it without a bundler.

/** The connector protocol this app speaks (`PROTOCOL_VERSION` of `curvyo-connector-core`). */
export const APP_PROTOCOL = 2;

/** What a job's progress counts: G-code lines, or HPGL and GP-GL commands (`specs/0159` criterion 94). */
export type CountUnit = "lines" | "commands";

/** The unit of a connector whose controller reported `info`: commands on the cutter dialects. */
export function countUnit(info: ControllerInfo | null): CountUnit {
  return info?.dialect === "hpgl" || info?.dialect === "gpgl" ? "commands" : "lines";
}

/** The Stopped line of an HPGL or GP-GL job (`specs/0159` criterion 97, UX 25.4). */
export const CUTTER_STOPPED_TEXT = "Stopped. The cutter finishes what it has already received.";

/** The state of the connector's job, as the protocol sends it (`State` in `curvyo-connector-core`). */
export type JobState =
  | {
      name:
        | "NoController"
        | "Idle"
        | "Receiving"
        | "Ready"
        | "AwaitingLocalStart"
        | "Homing"
        | "Jogging"
        | "Framing"
        | "Focusing"
        | "Pulsing"
        | "Running"
        | "Paused"
        | "Alarm";
    }
  | { name: "Done"; result: "Completed" | "Stopped" | "Failed" };

/** The `Status` message. */
export interface StatusMessage {
  type: "Status";
  state: JobState;
  job: {
    job_id: string;
    line: number;
    lines: number;
    elapsed_ms: number;
    /** A restart from a line: the line it began at (`specs/0118` 2e); absent otherwise. */
    from_line?: number | null;
    /** The restart moves the head to its line with the laser off; absent when false. */
    entering?: boolean;
  } | null;
  position: [number, number, number] | null;
  alarm: string | null;
  /** The sentence that explains the state (`specs/0127`); absent when there is none. */
  detail?: string | null;
  /** In `Done { Stopped }`: who stopped the job as `jobs.log` names it (`specs/yccg-cloud` criterion 119); absent otherwise. */
  stopped_by?: string | null;
  /** The job waits for the controller itself (`specs/bkdk` S1-C31): `tool_change` while LinuxCNC's `M6` waits, `draining` while a pending Pause waits for a
   * Smoothieware queue or a Duet rather than for homing. */
  wait?: "tool_change" | "draining" | "other" | null;
  /** A Pause waits for the controller's first moment to hold (`specs/0133`); absent when false. */
  pause_pending?: boolean;
  /** The member whose start or resume waits for an owner (`specs/0128`); absent otherwise. */
  requested_by?: string | null;
  /** The held job's name, from a configured connector (`specs/0128`). */
  job_name?: string | null;
  /** The client that sent the held job, from a configured connector (`specs/0128`). */
  sent_by?: string | null;
  /** The controller has been homed since the connector identified it (`specs/0118` 13); absent when false. */
  homed?: boolean;
  /** The head's machine position, when the controller reported it (`specs/0118` 14). */
  machine_position?: [number, number, number] | null;
  /** The controller's work coordinate offset, when it reported one (`specs/0118` 14). */
  work_offset?: [number, number, number] | null;
  /** The frame that runs or waits for a confirmation (`specs/0118` 2b); absent otherwise. */
  frame_id?: string | null;
  /** The go to point's target, clamped to the travel, in job file coordinates, while it moves,
   * pulses or waits (`specs/0118` 2d); absent otherwise. */
  target?: [number, number] | null;
  /** The job holds at a tool change's `M0` (`specs/0161` criterion 99): the comment before it,
   * also through a jog or Home of the hold; absent otherwise. */
  tool_change?: string | null;
  /** The job paused because an add-on's hook call failed (`specs/qg91-machine-heads` criterion
   * 52); only for an app that asked for add-ons, absent otherwise. */
  addon_failure?: { id: string; cause: string } | null;
  /** The connector's jog device (an input hook) is armed and may jog (`specs/3q0n` S6-C8); absent when false. */
  hook_armed?: boolean;
  /** The tool-change guide of the change the job stands in (`specs/3q0n` S7-C11); absent otherwise. */
  change?: GuideView | null;
  /** Where the last tool change ended, until the next job's guide begins (`specs/3q0n` S9-C19);
   * absent from an older connector. */
  stopped_at?: StopRecord | null;
}

/** Where a tool change stood when it ended (`StopRecord` in `curvyo-connector-core`). */
export interface StopRecord {
  tool: number;
  /** The index of the change in the plan; 0 is the reference run when the plan has one. */
  change: number;
  /** The first row that was not done or confirmed. */
  row: string | null;
  /** The last reported machine position. */
  mpos: [number, number, number] | null;
}

/** How a row of the guide stands (`RowState` in `curvyo-connector-core`). */
export type GuideRowState = "waiting" | "done" | "confirmed" | "failed";

/** The guide of one change as the connector sends it (`GuideView`, ADR bnmk decision 1). */
export interface GuideView {
  change: number;
  tool: number;
  reference?: boolean;
  /** The hold the job stands at; absent while the measuring lines run. */
  hold?: number | null;
  rows: { row: string; state: GuideRowState }[];
  offered: boolean;
  ready: boolean;
  failure?: { code: string; text?: string } | null;
}

/** Who this app is on the connector (`specs/0128` A26): from the login answer, not stored. */
export interface Session {
  role: "Owner" | "Member";
  clientName: string;
  /** The connector's owner label ("Belongs to"); `null` without one. */
  ownerLabel: string | null;
}

/** The state line while a Pause waits for the job's homing to end (`specs/0133` UX notes H1). */
export const PAUSE_PENDING_TEXT = "Pause after homing";

/** Whether a pending Pause waits for the job's own homing (every status that does not say it
 * drains). A pending Pause of Smoothieware (the queue drains) or the Duet (pausing, or an upload)
 * has no cause text: the state line says "Running" until the controller is held (`specs/bkdk`
 * UX 8.5). */
export function pauseWaitsForHoming(status: StatusMessage | null): boolean {
  return status?.pause_pending === true && status.wait !== "draining";
}

/** The connector refused a Pause: no job runs (the Home button's homing, `specs/0133` H8). */
export const NO_JOB_TO_PAUSE_TEXT = "No job to pause";

/** What the controller reported (`ControllerInfo`, `specs/0127` G19). */
export interface ControllerInfo {
  name: string;
  firmware: string;
  /** The language it speaks (protocol 1, `specs/0159` criterion 94); absent before protocol 1. */
  dialect?: "gcode" | "hpgl" | "gpgl";
  /** What a G-code controller drives; absent for the cutter dialects. */
  mode?: string | null;
  /** The dialect keys it takes (`mill-linuxcnc`, `mill-grbl`, ...); absent on an older connector. */
  dialect_keys?: string[] | null;
  baud?: number | null;
  settings?: ControllerSettings | null;
}

/** What the controller reported of its settings (`$$`); an axis it did not report is absent. */
export interface ControllerSettings {
  laser_mode: boolean | null;
  s_max: number | null;
  travel: [number, number] | null;
  /** `$110` to `$112` in mm/min (`specs/0174`). */
  rapid?: { x?: number; y?: number; z?: number };
  /** `$120` to `$122` in mm/s². */
  acceleration?: { x?: number; y?: number; z?: number };
  travel_z?: number;
  /** `$22`: whether the machine homes; absent when the controller did not say (`specs/x0k2-continue-job`). */
  homing?: boolean | null;
}

/** Why the connector could not be used (`LinkError` of the host). */
export type LinkError =
  | { kind: "notPaired" }
  | { kind: "noCredentialStore" }
  | { kind: "badAddress" }
  | { kind: "unreachable"; address: string }
  | { kind: "timedOut" }
  | { kind: "keyChanged"; stored: string; presented: string }
  | { kind: "noLongerPaired" }
  | { kind: "protocolMismatch"; connector: number }
  | { kind: "inMaintenance" }
  | { kind: "memberOnly" }
  /** The profile holds no machine of its connector: nothing was sent (`specs/0177` criterion 41). */
  | { kind: "noMachinePicked" }
  /** The connector no longer has the profile's machine (`specs/0177` criterion 21). */
  | { kind: "machineRemoved" }
  | { kind: "other"; message: string };

/** One machine in a connector's `Machines` (`curvyo-connector-core::MachineSummary`). */
export interface MachineSummary {
  id: string;
  name: string;
  /** The controller's kind as the config names it, for example `grbl-serial`. */
  kind: string;
  spindle?: boolean;
  fixed?: boolean;
  controller?: ControllerInfo | null;
  formats?: { version: string; canonical: number[]; config?: number[] } | null;
  /** What its frames take (`specs/0140`, ADR zc4t): the loop and the power cap of the attached
   * controller; absent from an older connector. */
  frame?: { looped: boolean; power_cap_permille: number } | null;
  jobs_head?: { n: number; hash: string } | null;
  state: JobState;
  /** The controller's alarm text. */
  alarm?: string | null;
  detail?: string | null;
  /** Progress of the held job. */
  job?: { job_id: string; line: number; lines: number; elapsed_ms: number } | null;
  job_name?: string | null;
  waiting?: number;
}

export type TestAnswer =
  | {
      kind: "connected";
      controller: string | null;
      controllerInfo: ControllerInfo | null;
      protocol: number;
      version: string;
      connectorName: string;
      /** The connector's machines (`specs/0177` criterion 19). */
      machines?: MachineSummary[];
      /** The profile's machine as it stands; `null` while `machineError` says why. */
      status: StatusMessage | null;
      /** `noMachinePicked` or `machineRemoved`: the connector answers, the profile has no machine
       * there. */
      machineError?: LinkError | null;
      /** This app's role and name, and the owner label; absent from a connector before `0128`. */
      role?: "Owner" | "Member" | null;
      clientName?: string | null;
      ownerLabel?: string | null;
      /** `formats.canonical` in `Machines`: the canonical versions the connector reads (`specs/bkdk`
       * S1b-C36); absent from an older connector and from one whose controller takes none. */
      canonical?: number[] | null;
      /** `formats.config` in `Machines`: the machine config versions the connector reads (`specs/bkdk`
       * S2-C13); absent for format 1 only. */
      configFormats?: number[] | null;
      /** `frame.looped` in `Machines`: the connector loops a frame with its controller (`specs/0140`,
       * ADR zc4t); false for a controller that does not, absent or null from an older connector. */
      frameLoop?: boolean | null;
      framePowerCap?: number | null;
    }
  /** A connector in maintenance mode, reached without a pairing (`specs/0128` UX notes 8.4). */
  | { kind: "maintenance"; protocol: number; version: string; fingerprint: string; closesInS: number; ports: string[] }
  | { kind: "failed"; error: LinkError };

export type PairAnswer =
  /** `machines`: the ids of the connector's machines; `newKey` when it shows another key than the
   * pairing before (`specs/0177` MM13). */
  | { kind: "paired"; connectorName: string; fingerprint: string; machines: string[]; newKey: boolean }
  | { kind: "wrongCode"; attemptsLeft: number }
  | { kind: "codeSpent" }
  | { kind: "codeExpired" }
  | { kind: "codeNotValid" }
  | { kind: "failed"; error: LinkError };

export type SendAnswer =
  | { kind: "cancelled" }
  | { kind: "ready"; name: string; lines: number; bytes: number }
  | { kind: "rejected"; name: string; reason: string; text?: string }
  | { kind: "unreadable"; name: string }
  | { kind: "failed"; error: LinkError };

export type CommandAnswer =
  | { kind: "done" }
  | { kind: "wrongState" }
  /** The connector refused with words of its own ("LinuxCNC is off", `specs/bkdk` S1-C42). */
  | { kind: "refused"; text: string }
  | { kind: "unknownJob" }
  | { kind: "homeRequired" }
  /** The connector is older than the message sent (a typed jog, `specs/3q0n` S4-C5). */
  | { kind: "unsupported" }
  /** A path's target lies outside the travel; nothing was sent (`specs/3q0n` S4c-C10). */
  | { kind: "outsideTravel" }
  | { kind: "failed"; error: LinkError };

/** One line of the row: its words and how it looks. */
export interface Line {
  text: string;
  failure: boolean;
  /** A press's failure that reads under the job block, which stays ("Stop did not reach Laser PC:
   * it cannot be reached.", `specs/yccg-cloud` ux-notes 22.2 S1). */
  below?: boolean;
}

const neutral = (text: string): Line => ({ text, failure: false });
const failure = (text: string): Line => ({ text, failure: true });

/** The link line for an error (UX notes §4); `null` when the error has no line of its own. */
export function errorLine(error: LinkError): Line {
  switch (error.kind) {
    case "notPaired":
      return neutral("Not paired");
    case "noCredentialStore":
      return failure("No credential store on this computer");
    case "badAddress":
      return failure("Not a valid address");
    case "unreachable":
      return failure(`Nothing answers at ${error.address}`);
    case "timedOut":
      return failure("Timed out");
    case "keyChanged":
      return failure("This connector's key changed");
    case "noLongerPaired":
      return neutral("No longer paired");
    case "protocolMismatch":
      // `specs/0177` criterion 17: a connector of another protocol lists nothing.
      return failure(
        error.connector < APP_PROTOCOL
          ? "Update the connector."
          : "This connector is newer than the app. Update the app.",
      );
    case "inMaintenance":
      return failure("Connector in maintenance mode");
    case "memberOnly":
      return failure("This app is a member");
    case "noMachinePicked":
      return neutral("No machine picked");
    case "machineRemoved":
      return failure("Machine removed");
    case "other":
      return failure(error.message);
  }
}

/** The line after a connection test. */
export function testLine(answer: TestAnswer): Line {
  if (answer.kind === "failed") {
    return errorLine(answer.error);
  }
  if (answer.kind === "maintenance") {
    return neutral(`Connected, maintenance mode, protocol ${answer.protocol}, connector ${answer.version}`);
  }
  if (answer.machineError) return errorLine(answer.machineError);
  const controller = answer.controller ?? "none";
  return neutral(
    `Connected, controller answered: ${controller}, protocol ${answer.protocol}, connector ${answer.version}`,
  );
}

/** The line after a pairing attempt that did not pair; `null` when it paired. */
export function pairLine(answer: PairAnswer): Line | null {
  switch (answer.kind) {
    case "paired":
      return null;
    case "wrongCode":
      return failure(
        `Wrong code, ${answer.attemptsLeft} ${answer.attemptsLeft === 1 ? "attempt" : "attempts"} left`,
      );
    case "codeSpent":
      return failure("Code spent");
    case "codeExpired":
      return failure("Code expired");
    case "codeNotValid":
      return failure("Code not valid");
    case "failed":
      return errorLine(answer.error);
  }
}

/** The chosen job file could not be read; the connector was never asked. */
export const UNREADABLE_TEXT = "Could not read the file";

/** Forgetting the pairing failed: the credential store would not remove the record. */
export const FORGET_FAILED_TEXT = "Could not forget the pairing";

/** Pairing needs a credential store to keep the key and the token in, so without one (or while a
 * pairing exists) the Pair row is not shown. */
export function pairRowShown(state: { paired: boolean; noStore: boolean; maintenance: boolean }): boolean {
  return !state.paired && !state.noStore && !state.maintenance;
}

/** The connector holds another job than the one a command named. */
export const UNKNOWN_JOB_TEXT = "The connector holds another job";

const REFUSALS: Record<string, string> = {
  NotAscii: "Not plain ASCII text",
  TooLarge: "Larger than 64 MiB",
  HashMismatch: "Hash mismatch",
  Busy: "Connector busy",
  NoController: "No controller",
  LaserModeOff: "Laser mode is off ($32=0)",
  LaserModeUnknown: "Laser mode unknown ($32 not read)",
  // The list holds 20 jobs or 256 MiB (`specs/0132` UX notes section 5).
  ListFull: "List full",
  // `require_home` is on and the machine was not homed (`specs/0169` criterion 19).
  HomeRequired: "Home the machine first",
  // An older connector sends the code without words (`specs/bkdk` ux-notes 1.4, Proposal).
  ModeMismatch: "Not received: Not for this machine's mode",
  DialectMismatch: "Not received: Not for this controller",
  NotForController: "Not received: Not for this controller yet",
  NotCanonical: "Not received: Not a canonical job",
};

/** The footer's line for a Start the connector refused until the machine is homed. */
export const HOME_REQUIRED_TEXT = "Home the machine first";

/** The words of a refused job; the alarm explains a `Busy` (Q19). The connector's own words,
 * when it sent some (`said`), are shown as sent: "Not received: <words>" (`specs/bkdk` S1-C28). */
export function refusalText(reason: string, alarm: string | null, said?: string): string {
  if (said !== undefined && said !== "") {
    return `Not received: ${said}`;
  }
  if (reason === "Busy" && alarm !== null) {
    return `Machine in alarm: ${alarm}`;
  }
  return REFUSALS[reason] ?? reason;
}

/** The states in which a job or a homing is in flight: a dropped connection is then "Connection
 * lost" (`specs/0118` M9). */
export function jobIsActive(state: JobState): boolean {
  return ["Receiving", "Ready", "AwaitingLocalStart", "Homing", "Jogging", "Framing", "Focusing", "Pulsing", "Running", "Paused"].includes(
    state.name,
  );
}

/** Whether a pushed status ends a shown refusal (UX notes §8, "A refusal stays until the next
 * Send, test or state change"): the job moved into another state that has a line count, or the
 * controller went into Alarm or away, whose line and Unlock button a refusal must not hide
 * (`specs/0127` UX notes section 6). A refused send passes through Receiving back to Idle, and
 * that late push must not clear it. */
export function clearsRefusal(last: StatusMessage | null, next: StatusMessage): boolean {
  const changed =
    last === null ||
    last.state.name !== next.state.name ||
    (last.state.name === "Done" && next.state.name === "Done" && last.state.result !== next.state.result);
  const controllerChanged = next.state.name === "Alarm" || next.state.name === "NoController";
  return changed && (hasProgress(next) || controllerChanged);
}

/** Which job buttons apply in a state (UX notes §7); `null` is "no status yet". */
export interface JobButtons {
  send: boolean;
  start: boolean;
  startName: "Start" | "Resume" | "Confirm start" | "Confirm resume";
  pause: boolean;
  stop: boolean;
}

/** What an owner app's Start slot confirms (`specs/0128` UX notes 8.2): a member's waiting start
 * or resume; `null` for a member app, no request, or the foreground wait for Enter. */
export function confirmKind(status: StatusMessage | null, session: Session | null): "Confirm start" | "Confirm resume" | null {
  // A waiting Home carries no job: it is confirmed in the Home slot (`confirmsHome`).
  if (status?.state.name !== "AwaitingLocalStart" || !status.requested_by || status.job === null || session?.role !== "Owner") return null;
  return (status.job?.line ?? 0) > 0 ? "Confirm resume" : "Confirm start";
}

/** Whether an owner app's Home slot confirms a member's waiting Home (`specs/0118` 37, W27): the
 * waiting request carries a requester and no job. */
export function confirmsHome(status: StatusMessage | null, session: Session | null): boolean {
  return (
    status?.state.name === "AwaitingLocalStart" &&
    !!status.requested_by &&
    status.job === null &&
    !status.frame_id &&
    session?.role === "Owner"
  );
}

/** Whether an owner app's Frame slot confirms a member's waiting frame (`specs/0118` 2b, W36). */
export function confirmsFrame(status: StatusMessage | null, session: Session | null): boolean {
  return status?.state.name === "AwaitingLocalStart" && !!status.requested_by && !!status.frame_id && session?.role === "Owner";
}

export function jobButtons(
  state: JobState | null,
  pausePending = false,
  confirm: "Confirm start" | "Confirm resume" | null = null,
): JobButtons {
  const none: JobButtons = { send: false, start: false, startName: "Start", pause: false, stop: false };
  if (state === null) {
    return { ...none, send: true };
  }
  switch (state.name) {
    case "Idle":
    case "Done":
      return { ...none, send: true };
    case "Receiving":
      // Another app's send arrives; this app's goes to the job list (`specs/0132`).
      return { ...none, send: true };
    case "Ready":
      return { ...none, send: true, start: true, stop: true };
    case "AwaitingLocalStart":
      // An owner confirms a member's request in the Start slot, not armed (`0128` V14, V15).
      if (confirm !== null) return { ...none, send: true, start: true, startName: confirm, stop: true };
      return { ...none, send: true, stop: true };
    case "Homing":
    case "Jogging":
    case "Framing":
    case "Focusing":
    case "Pulsing":
      // Stop ends a homing, a jog, a frame or a go to point too and never asks (`specs/0118`
      // criteria 5, 10, 26).
      return { ...none, stop: true };
    case "Running":
      // A pending pause is cancelled by Resume; Pause shows it as waiting (`specs/0133` H3, H6).
      if (pausePending) return { ...none, send: true, start: true, startName: "Resume", stop: true };
      return { ...none, send: true, pause: true, stop: true };
    case "Paused":
      return { ...none, send: true, start: true, startName: "Resume", stop: true };
    default:
      return none;
  }
}

/** Binary units, one decimal under 10 (UX notes §8): "812 B", "4.2 KiB", "120 KiB", "3.5 MiB". */
export function formatSize(bytes: number): string {
  const units = ["B", "KiB", "MiB", "GiB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  if (unit === 0) {
    return `${bytes} B`;
  }
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}

/** "m:ss" under an hour, "h:mm:ss" from an hour. */
export function formatElapsed(ms: number): string {
  const total = Math.floor(ms / 1000);
  const seconds = String(total % 60).padStart(2, "0");
  const minutes = Math.floor(total / 60) % 60;
  const hours = Math.floor(total / 3600);
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, "0")}:${seconds}`
    : `${minutes}:${seconds}`;
}

/** A thousands comma: "5,000". */
export function formatCount(n: number): string {
  return String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

/** What the job block knows beyond the status (the job this app sent). */
export interface HeldJob {
  name: string;
  lines: number;
  bytes: number;
}

/** The longest waiting line before names are cut (`specs/0128` UX notes 8.3). */
const WAITING_MAX = 70;

/** `text` with `name` cut at its end ("…") so that the line stays within 70 characters. */
function fitName(build: (name: string) => string, name: string): string {
  let cut = name;
  while (build(cut).length > WAITING_MAX && cut.length > 1) {
    cut = cut.slice(0, -1);
  }
  return cut === name ? build(name) : build(`${cut.slice(0, -1)}…`);
}

/** The words of a start that waits (`specs/0128` UX notes 8.3): the owner app names the member,
 * a member app the owner; the foreground wait for Enter as built. */
export function waitingText(status: StatusMessage, session: Session | null): string {
  const member = status.requested_by;
  if (!member) return "Waiting for the start at the machine";
  const line = status.job?.line ?? 0;
  if (session?.role === "Owner") {
    // A member's Home or frame waits without a job (`specs/0118` 37, 2b).
    if (status.frame_id) return fitName((n) => `Frame requested by ${n}`, member);
    if (status.job === null) return fitName((n) => `Home requested by ${n}`, member);
    return line > 0
      ? fitName((n) => `Resume requested by ${n} at line ${formatCount(line)}`, member)
      : fitName((n) => `Start requested by ${n}`, member);
  }
  const owner = session?.ownerLabel ?? "an owner";
  if (!session || member === session.clientName) {
    return fitName((n) => `Waiting for ${n} to confirm`, owner);
  }
  return fitName((n) => `${n} waits for ${owner} to confirm`, member);
}

/** The text of "Stopped at line 1,204 by Laptop" (`curvyo-ui-core::stopped_by`): passed in, because
 * this file loads without the wasm module; `by` is empty when the connector names none. */
export type StoppedText = (line: number, by: string) => string;
/** What the job block says while a LinuxCNC `M6` waits (`specs/bkdk` UX 1.4). */
export const TOOL_WAIT_TEXT = "Waiting for the tool change at the controller";

/** Why Resume does nothing while the controller's tool change waits; `null` otherwise. */
export const TOOL_WAIT_RESUME_CAUSE = "Confirm the tool change at the controller";

/** The state line of the job block (UX notes §8); `null` when there is no block. */
export function jobStateLine(
  status: StatusMessage,
  held: HeldJob | null,
  session: Session | null = null,
  unit: CountUnit = "lines",
  stoppedText?: StoppedText,
): Line | null {
  const lines = status.job?.lines ?? held?.lines ?? 0;
  const line = status.job?.line ?? 0;
  switch (status.state.name) {
    case "Receiving":
      return neutral(held ? `Sending ${held.name}` : "Receiving a job");
    case "Ready":
      // A refused homing keeps the job and names its cause until the next state (`0118` §5).
      if (stateFailure(status) !== null) return failure(stateFailure(status) as string);
      return neutral(
        held ? `Ready: ${held.name}, ${formatCount(held.lines)} ${unit}, ${formatSize(held.bytes)}` : "Ready",
      );
    case "AwaitingLocalStart":
      return neutral(waitingText(status, session));
    case "Homing":
      return neutral("Homing");
    case "Jogging":
      // The state of any jog on the connector, in every app (`specs/0118` 19, W23); no bar, no counts.
      return neutral("Jogging");
    case "Framing":
      // A frame is no job: neutral, no bar (`specs/0118` 22, W32).
      return neutral("Framing");
    case "Focusing":
      // A go to point's move and its pulse: neutral, no bar, in every app (`specs/0118` W58).
      return neutral("Focus point");
    case "Pulsing":
      return neutral("Pulse");
    case "Running":
      // A Pause or Resume the controller did not take ("No control of LinuxCNC", `specs/bkdk` UX 1.4):
      // the run goes on, the bar stays.
      if (stateFailure(status) !== null) return failure(stateFailure(status) as string);
      if (pauseWaitsForHoming(status)) return neutral(PAUSE_PENDING_TEXT);
      // A restart from a line (`specs/0118` W73): the move first, then the job's own lines.
      if (status.job?.from_line != null) {
        const from = formatCount(status.job.from_line);
        return neutral(status.job.entering === true ? `Moving to line ${from}` : `Running from line ${from}`);
      }
      // A GP-GL cutter that is not ready holds the job (`specs/0159` criterion 98, UX 25.4).
      if (controllerWord(status)?.startsWith("Cutter not ready") === true) return neutral(controllerWord(status) as string);
      return neutral("Running");
    case "Paused":
      if (stateFailure(status) !== null) return failure(stateFailure(status) as string);
      // LinuxCNC's M6 waits for the changer, not for this app (`specs/bkdk` S1-C31, UX 1.4).
      if (status.wait === "tool_change") {
        return neutral(`Paused at line ${formatCount(line + 1)}: ${TOOL_WAIT_TEXT}`);
      }
      return neutral("Paused");
    case "Done":
      // A go to point, jog or frame from Done that ended short names its cause as from Idle and
      // Ready (`specs/0118` 35 c); the job's line comes back with the next state.
      if (status.state.result !== "Failed" && stateFailure(status) !== null) {
        return failure(stateFailure(status) as string);
      }
      switch (status.state.result) {
        case "Completed":
          if (status.job?.from_line != null) {
            return neutral(`Completed, lines ${formatCount(status.job.from_line)} to ${formatCount(lines)}`);
          }
          return neutral(`Completed, ${formatCount(lines)} ${unit}`);
        case "Stopped":
          // A cutter buffers what it received and has no abort every model takes (criterion 97).
          if (unit === "commands") return neutral(CUTTER_STOPPED_TEXT);
          // A Duet stopped before its file began (`specs/bkdk` S3j-C12) ran nothing: line 0 is no line.
          if (line === 0) return neutral(status.stopped_by ? `Stopped by ${status.stopped_by}` : "Stopped");
          return neutral(stoppedText ? stoppedText(line, status.stopped_by ?? "") : `Stopped at line ${formatCount(line)}`);
        case "Failed":
          return failure(status.detail ?? `Failed at line ${formatCount(line)}`);
      }
      return null;
    case "Alarm":
      return failure(`Alarm: ${status.alarm ?? ""}`);
    case "NoController":
      return status.detail ? failure(status.detail) : neutral("No controller");
    case "Idle": {
      // A lost job's sentence stays after the reconnect until the next job state (UX notes V7);
      // a refused homing names its cause ("Homing is not enabled (error 5)", `0118` §5).
      const text = stateFailure(status);
      return text === null ? null : failure(text);
    }
    default:
      return null;
  }
}

/** Whether `detail` names a job the connector lost: a safety state, read out as an alert. */
export function isLossText(detail: string | null | undefined): boolean {
  return (
    typeof detail === "string" &&
    (detail.startsWith("Lost the controller") || detail.startsWith("Could not confirm the machine stopped"))
  );
}

/** The sentence of a failure in `Idle`, `Ready` or `Done`: a lost job, a refused homing or a go to
 * point that ended short; never the controller's own state word ("Controller state: Door"), never
 * the "Stopping" of a stop. */
export function stateFailure(status: StatusMessage): string | null {
  const detail = status.detail ?? null;
  if (detail === null || detail === "" || detail === "Stopping" || controllerWord(status) !== null) return null;
  return detail;
}

/** Whether the job line is an alert (UX notes section 9): an alarm, a lost job, a refused homing
 * or a go to point that ended short, which answers the maker's press (`specs/0118` UX notes
 * section 5). */
export function jobLineAlerts(status: StatusMessage | null): boolean {
  if (status === null) return false;
  const name = status.state.name;
  const settled = name === "Idle" || name === "Ready" || (name === "Done" && status.state.result !== "Failed");
  const running = name === "Running" || name === "Paused";
  const failed = (settled || running) && stateFailure(status) !== null;
  return status.state.name === "Alarm" || isLossText(status.detail) || failed;
}

/** GRBL's own state word outside the job's states ("Door"), from "Controller state: Door". */
export function controllerWord(status: StatusMessage | null): string | null {
  const prefix = "Controller state: ";
  return status?.detail?.startsWith(prefix) ? status.detail.slice(prefix.length) : null;
}

/**
 * Why a job that holds a power ramp is not started now (`specs/3q0n` S12-C7, UX 16.6), `null` when
 * it may be. The app sees the state word and whether a status arrived; a status older than 2 s,
 * the door pin and laser mode are the connector's to refuse at the wire.
 */
export function rampStartRefusal(status: StatusMessage | null): string | null {
  if (status === null) return "Not started: no recent status from the controller.";
  if (controllerWord(status) === "Door") return "Not started: the door is open.";
  if (status.state.name === "Alarm") return "Not started: the machine is in Alarm.";
  return null;
}

/** One decimal, never "-0.0" for a value that rounds to zero. */
function tenths(value: number): string {
  const rounded = Math.round(value * 10) / 10;
  return (rounded === 0 ? 0 : rounded).toFixed(1);
}

/** One decimal, the decimal only when needed: "400", "406.4". */
function millimetres(value: number): string {
  const tenths = Math.round(value * 10) / 10;
  return Number.isInteger(tenths) ? String(tenths) : tenths.toFixed(1);
}

/** The rows of the Controller block (`specs/0127` UX notes section 2); a value the controller did
 * not report has no row. */
export function controllerRows(info: ControllerInfo, status: StatusMessage | null): [string, string][] {
  const rows: [string, string][] = [["Controller", `${info.name} ${info.firmware}`]];
  const word = controllerWord(status);
  if (word !== null) rows.push(["State", word]);
  if (info.baud) rows.push(["Baud rate", formatCount(info.baud)]);
  const settings = info.settings;
  if (settings?.laser_mode != null) rows.push(["Laser mode", settings.laser_mode ? "On" : "Off"]);
  if (settings?.s_max != null) rows.push(["Max power", formatCount(Math.round(settings.s_max))]);
  if (settings?.travel) {
    rows.push(["Travel", `${millimetres(settings.travel[0])} × ${millimetres(settings.travel[1])} mm`]);
  }
  if (status?.position) {
    const [x, y] = status.position;
    rows.push(["Position", `X ${tenths(x)}, Y ${tenths(y)} mm`]);
  }
  return rows;
}

/** Whether the job block shows a progress bar and the counts (UX notes §8 table). */
export function hasProgress(status: StatusMessage): boolean {
  switch (status.state.name) {
    case "AwaitingLocalStart":
    case "Running":
    case "Paused":
    case "Done":
      return true;
    case "Alarm":
      return status.job !== null;
    default:
      return false;
  }
}

/** What is typed in the Code field, cut as typed (UX notes §6): at most 9 characters, upper case. */
export function typedCode(text: string): string {
  return text.toUpperCase().slice(0, 9);
}

/** Whether the field holds 8 characters of the code's alphabet (spaces and hyphens ignored). */
export function codeComplete(text: string): boolean {
  return /^[0-9A-TV-Z]{8}$/.test(text.toUpperCase().replace(/[-\s]/g, ""));
}

/** The accessible text of the trust block (`specs/0128` UX notes 8.1): "Paired with workshop-laser,
 * belongs to Marc, this app is a member, key 3F2A ...". */
export function trustLabel(paired: { connectorName: string; fingerprint: string }, session: Session | null): string {
  const parts = [`Paired with ${paired.connectorName}`];
  if (session?.ownerLabel) parts.push(`belongs to ${session.ownerLabel}`);
  if (session) parts.push(`this app is ${session.role === "Owner" ? "an owner" : "a member"}`);
  parts.push(`key ${paired.fingerprint}`);
  return parts.join(", ");
}

/** The fingerprint as two lines of 4 groups (UX notes §5). */
export function fingerprintLines(fingerprint: string): [string, string] {
  const groups = fingerprint.split(" ");
  return [groups.slice(0, 4).join(" "), groups.slice(4).join(" ")];
}
