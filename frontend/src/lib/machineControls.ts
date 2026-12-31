// The rules of the Machine controls footer of the Operations tab (`specs/0118-machine-control`
// UX notes sections 4, 5, 6 and 8): Home's state and cause, the one state line of the tab, and the
// line that replaces the toolbar while the connector cannot be used. Pure, so the tests load it
// without a bundler.
import { type Busy, type LinkEntry } from "./connectorLink.ts";
import {
  type Line,
  type StatusMessage,
  clearsRefusal,
  confirmsHome,
  controllerWord,
  countUnit,
  errorLine,
  PAUSE_PENDING_TEXT,
  pauseWaitsForHoming,
  TOOL_WAIT_RESUME_CAUSE,
  hasProgress,
  jobButtons,
  jobLineAlerts,
  jobStateLine,
  refusalText,
  type StoppedText,
  waitingText,
} from "./connectorText.ts";
import { type ListEntry } from "./jobList.ts";
import { withName } from "./sendLine.ts";

/** What Home shows: whether a press does something, the busy look, and the tooltip's second line.
 * `name` is "Confirm home" while a member's Home waits for this owner app (`specs/0118` 37, W27). */
export interface HomeButton {
  enabled: boolean;
  busy: boolean;
  cause: string | null;
  name?: "Home" | "Confirm home";
}

/** GRBL's states in which the connector refuses Home outside Alarm (`specs/0127` G4, `0118` M3). */
const REFUSING_WORDS = ["Door", "Check", "Sleep"];

/** Whether the job holds at a tool change's `M0` (`specs/0161` criterion 99): GRBL stands Idle,
 * so the pad, Zero X Y, Zero Z and Home are enabled (`ux-notes.md` 23.3). */
export function inToolChange(status: StatusMessage | null | undefined): boolean {
  return status?.state.name === "Paused" && typeof status.tool_change === "string";
}

/** The Paused line of a tool change's hold when the app did not send the job itself: "Paused at
 * line 412: Tool change: T2 Drill 3 mm" (`specs/0161` 79, 99); `null` outside the hold. */
export function toolChangeLine(status: StatusMessage | null | undefined): string | null {
  if (!inToolChange(status) || status?.job === null || status?.job === undefined) return null;
  const line = `Paused at line ${(status.job.line + 1).toLocaleString("en-US")}`;
  return status.tool_change ? `${line}: ${status.tool_change}` : line;
}

/** The controllers whose motion Curvyo does not drive yet, by the dialect key their connector takes
 * and by the name it reports (`specs/bkdk` UX 1.4 and 8.3, one table). */
const WITHOUT_MOTION: ReadonlyArray<{ key: string; name: string }> = [
  { key: "mill-linuxcnc", name: "LinuxCNC" },
  { key: "mill-smoothie", name: "Smoothieware" },
  { key: "laser-smoothie", name: "Smoothieware" },
  { key: "mill-duet", name: "Duet" },
];

/** The name of the controller the connector drives when Curvyo does not move it yet (LinuxCNC,
 * Smoothieware, Duet); `null` for every other. */
export function withoutMotion(entry: LinkEntry): string | null {
  const keys = entry.controller?.dialect_keys;
  // The connector says it in `dialect_keys`; the name only for one that sends no keys. A connector
  // without the adapter sends an empty list: the name still says whose controller it is.
  if (Array.isArray(keys) && keys.length > 0) return WITHOUT_MOTION.find((c) => keys.includes(c.key))?.name ?? null;
  return WITHOUT_MOTION.find((c) => c.name === entry.controller?.name)?.name ?? null;
}

/** The cause of a control that controller does not take yet: "Not for Smoothieware yet" (the
 * connector refuses them with the same words); `null` for a controller Curvyo drives. */
export function notForController(entry: LinkEntry): string | null {
  const name = withoutMotion(entry);
  return name === null ? null : `Not for ${name} yet`;
}

/** Whether the connector drives LinuxCNC. */
export function drivesLinuxcnc(entry: LinkEntry): boolean {
  return withoutMotion(entry) === "LinuxCNC";
}

/** Why Start / Resume is greyed beyond the state's own rule (`specs/bkdk` S1-C31, S1-C42); `null` when it is not. */
export function startResumeCause(entry: LinkEntry): string | null {
  const status = entry.status;
  if (status?.state.name === "Paused" && status.wait === "tool_change") return TOOL_WAIT_RESUME_CAUSE;
  const word = controllerWord(status ?? null);
  if (drivesLinuxcnc(entry) && (word === "Machine off" || word === "E-stop")) return `Controller state: ${word}`;
  return null;
}

/** Home in the footer (UX notes section 4 table): the first cause that applies wins. */
export function homeButton(entry: LinkEntry): HomeButton {
  const off = (cause: string | null): HomeButton => ({ enabled: false, busy: false, cause });
  const status = entry.status;
  const without = notForController(entry);
  if (without !== null) return off(without);
  if (entry.busy === "home" || status?.state.name === "Homing") {
    return { enabled: false, busy: true, cause: "Homing" };
  }
  // A member's Home waits: this owner app's Home slot confirms it, not armed (`0128` V15).
  if (confirmsHome(status, entry.session) && !entry.lost) {
    return { enabled: entry.busy === null, busy: false, cause: null, name: "Confirm home" };
  }
  switch (status?.state.name) {
    case "Jogging":
      return off("Jogging");
    case "Framing":
      return off("Framing");
    case "Focusing":
      return off("Focus point");
    case "Pulsing":
      return off("Pulse");
    case "Paused":
      if (inToolChange(status)) break;
      return off("A job is running");
    case "Running":
      return off("A job is running");
    case "AwaitingLocalStart":
      return off(waitingText(status, entry.session));
    case "Receiving":
      return off("Sending");
    case "NoController":
      return off(status.detail ?? "No controller");
    default:
      break;
  }
  if (entry.lost) return off("Connection lost");
  if (status === null || status === undefined) {
    if (entry.reading || entry.readError === null) return off("Testing");
    return off(errorLine(entry.readError).text);
  }
  const word = controllerWord(status);
  if (status.state.name !== "Alarm" && word !== null && REFUSING_WORDS.includes(word)) {
    return off(`Controller state: ${word}`);
  }
  if (entry.busy !== null) return off(null);
  return { enabled: true, busy: false, cause: null };
}

/** Why the pad's arrows are greyed, the first cause that applies (UX notes, Disabled arrows); `null`
 * when a press does something. `own` is whether a press of this pad is under way: its own jog is no
 * cause, another app's is ("Jogging"). Laser mode and "Not homed" are no causes. */
export function jogCause(entry: LinkEntry, own: boolean): string | null {
  const status = entry.status;
  const without = notForController(entry);
  if (without !== null) return without;
  if (entry.lost) return "Connection lost";
  if (status === null || status === undefined) {
    if (entry.reading || entry.readError === null) return "Testing";
    return errorLine(entry.readError).text;
  }
  switch (status.state.name) {
    case "Homing":
      return "Homing";
    case "Jogging":
      return own ? null : "Jogging";
    case "Framing":
      return "Framing";
    case "Focusing":
      return "Focus point";
    case "Pulsing":
      return "Pulse";
    case "Paused":
      if (inToolChange(status)) break;
      return "A job is running";
    case "Running":
      return "A job is running";
    case "AwaitingLocalStart":
      return waitingText(status, entry.session);
    case "Receiving":
      return "Sending";
    case "Alarm":
      return "Alarm";
    case "NoController":
      return status.detail ?? "No controller";
    default:
      break;
  }
  const word = controllerWord(status);
  return word !== null ? `Controller state: ${word}` : null;
}

/** The work position "X 10.00 Y 0.00 Z −2.00" of a CNC page's pad (`specs/0161` 97, UX 23.2),
 * from the status's work position; `null` before the machine reported one. */
export function positionReadout(status: StatusMessage | null | undefined, withZ = true): string | null {
  const p = status?.position ?? null;
  if (p === null) return null;
  const shown = (value: number) => {
    const text = (Math.abs(value) < 0.005 ? 0 : value).toFixed(2);
    return text.startsWith("-") ? `\u2212${text.slice(1)}` : text;
  };
  return withZ ? `X ${shown(p[0])} Y ${shown(p[1])} Z ${shown(p[2])}` : `X ${shown(p[0])} Y ${shown(p[1])}`;
}

/** The connector's cause for an entry whose position a machine without homing lost: for the app a
 * step (the Workpiece confirm clears it), never the cause of Continue job (criterion 20). */
export const POSITION_UNKNOWN = "Position unknown";

/** The word of the Continue bar's Machine step (`specs/x0k2-continue-job` ux-notes 2, 4, 9): a state
 * one press clears. On a machine that homes: not homed, in alarm or homing (Home, Unlock). On one that
 * cannot: "Alarm" (Unlock) and "Position unknown", which has no control because only the Workpiece
 * step proves it. The connector keeps refusing with the causes. */
export type MachineStep = "Not homed" | "Alarm" | "Homing" | "Position unknown";

/** Whether the controller said it has no homing (`$22=0`, criterion 20), or is Smoothieware; unknown is not this, so a
 * machine whose setting was not read keeps the flow of a machine that homes (criterion 22). */
export function cannotHome(entry: LinkEntry): boolean {
  // Smoothieware reports no homed flag (`specs/bkdk` UX 8.6): it is a machine that cannot home.
  return entry.controller?.settings?.homing === false || withoutMotion(entry) === "Smoothieware";
}

/** `null` when the machine needs nothing. `proved` is the owner's Workpiece confirm on a machine
 * without homing: with it the position is his word and the step is done. */
export function machineStep(entry: LinkEntry, row: ListEntry, mill: boolean, proved = false): MachineStep | null {
  const status = entry.status;
  if (entry.lost || status === null || status === undefined) return null;
  if (cannotHome(entry)) {
    if (status.state.name === "Alarm") return "Alarm";
    return row.restart_cause === POSITION_UNKNOWN && !proved ? POSITION_UNKNOWN : null;
  }
  if (!stepApplies(entry, mill)) return null;
  if (status.state.name === "Homing") return "Homing";
  if (status.state.name === "Alarm") return "Alarm";
  return notHomedCause(entry, row.restart_cause) ? "Not homed" : null;
}

/** Whether `cause` says the machine is not homed: "Not homed", or "<name> is not homed" of a controller that
 * keeps its own homed state and has the same-place proof (`specs/bkdk` UX 8.6; Duet, LinuxCNC). */
function notHomedCause(entry: LinkEntry, cause: string | null | undefined): boolean {
  if (cause === "Not homed") return true;
  const name = withoutMotion(entry);
  return name !== null && cause === `${name} is not homed`;
}

/** Whether a machine without homing runs on the owner's word: the position is unknown and he confirmed
 * the workpiece ("Position is your word", criterion 21). */
export function positionIsYourWord(entry: LinkEntry, row: ListEntry, proved: boolean): boolean {
  return cannotHome(entry) && proved && row.restart_cause === POSITION_UNKNOWN;
}

/** Whether the machine has a Machine step with Home: one that homes, laser and mill alike (`$22` as
 * the controller reported it); where it did not say, a mill as before. */
function stepApplies(entry: LinkEntry, mill: boolean): boolean {
  const homing = entry.controller?.settings?.homing;
  return homing === true || (homing == null && mill);
}

/** Why Continue job is greyed, the first cause that applies (`specs/x0k2-continue-job` ux-notes 9,
 * rewriting `specs/0118` W68); `null` when a press opens the Continue bar. The app adds only what
 * the connector cannot know (the connection and the status read) and its own words for a wait;
 * every other cause is the connector's, sent with the row, so the app greys with the rule the
 * connector refuses with. "Not homed" and "Alarm" of a mill are the bar's Machine step, no cause. */
export function continueCause(entry: LinkEntry, row: ListEntry, mill: boolean): string | null {
  const status = entry.status;
  if (entry.lost) return "Connection lost";
  if (status === null || status === undefined) {
    if (entry.reading || entry.readError === null) return "Testing";
    return errorLine(entry.readError).text;
  }
  if (status.state.name === "NoController") return status.detail ?? "No controller";
  // The words of a tool need are the Tool step's state, never the cause of Continue job (ux-notes 11).
  const toolWord = row.tool_need != null && (row.restart_cause === "Stopped at a tool change" || row.restart_cause === "Tool not measured");
  const cause = toolWord ? null : (row.restart_cause ?? null);
  const fromText = cause !== null && (cause.startsWith("Cannot rebuild") || cause === "Starts at the head position" || cause === "Retract height unknown" || cause === "Tool change needs a homed machine" || cause === "Not for laser jobs yet");
  if (!fromText && status.state.name === "AwaitingLocalStart") return waitingText(status, entry.session);
  // A machine without homing: the lost position is the Workpiece step, never a cause (criterion 20).
  if (cannotHome(entry) && cause === POSITION_UNKNOWN) return null;
  const step = machineStep(entry, row, mill);
  // The step takes the causes it clears; every other cause (a changed offset, a tool change) stays.
  const cleared = cause === null || cause === "Alarm" || notHomedCause(entry, cause);
  return (step === "Alarm" || step === "Not homed") && cleared ? null : cause;
}

/** Why Set origin here is greyed, the first cause that applies (`specs/0118` W40); `null` when a
 * press stores the head's position. It only reads the last status, so the motion rules of
 * criterion 8 do not apply: a waiting member command, Ready, Paused and Receiving are no causes. */
export function setOriginCause(entry: LinkEntry): string | null {
  const status = entry.status;
  if (entry.lost) return "Connection lost";
  if (status === null || status === undefined) {
    if (entry.reading || entry.readError === null) return "Testing";
    return errorLine(entry.readError).text;
  }
  if (status.state.name === "NoController") return status.detail ?? "No controller";
  if (status.position === null) return "No position from the machine";
  const word = controllerWord(status);
  switch (status.state.name) {
    case "Running":
    case "Homing":
    case "Jogging":
    case "Framing":
    case "Focusing":
    case "Pulsing":
      return "Machine is moving";
    case "Alarm":
      return "Alarm";
    default:
      break;
  }
  if (word === "Jog") return "Machine is moving";
  if (word !== null) return `Controller state: ${word}`;
  if (status.homed !== true) return "Not homed";
  return null;
}

/** "Work offset on the controller: X <x>, Y <y>" when the controller carries an offset beyond
 * 0.001 mm (`specs/0118` 14); Curvyo writes no `G10`, `G92` or `G54`. */
export function workOffsetNotice(status: StatusMessage | null): string | null {
  const offset = status?.work_offset ?? null;
  if (offset === null || (Math.abs(offset[0]) <= 0.001 && Math.abs(offset[1]) <= 0.001)) return null;
  const shown = (value: number) => String(Math.round(value * 1000) / 1000);
  return `Work offset on the controller: X ${shown(offset[0])}, Y ${shown(offset[1])}`;
}

/** What Pause shows: the same three things as Home. */
export type PauseButton = HomeButton;

/** Whether the connector keeps a Pause pending: while the job homes (`specs/0133`), while a Smoothieware
 * queue drains or while a Duet pauses (`specs/bkdk` UX 8.5). */
export function pausePending(status: StatusMessage | null): boolean {
  return status?.state.name === "Running" && status.pause_pending === true;
}

/** Pause in the toolbar: while pending it stays busy, driven by the status and without a time
 * limit, with "Pause after homing" as its second line (`specs/0133` UX notes H3, H5). */
export function pauseButton(entry: LinkEntry): PauseButton {
  if (pausePending(entry.status)) {
    return { enabled: false, busy: true, cause: pauseWaitsForHoming(entry.status) ? PAUSE_PENDING_TEXT : null };
  }
  const pause = jobButtons(entry.status?.state ?? null).pause;
  return { enabled: pause && entry.busy === null, busy: entry.busy === "pause", cause: null };
}

/** Whether the refusal of the maker's own press ends with `next`: when the job moves into another
 * state with a line count (as built), or, for a refusal that holds only in the state it was given
 * in (`refusedAt`: "No job to pause", `specs/0133` H8), at any other state. */
export function refusalEnds(last: StatusMessage | null, next: StatusMessage, refusedAt: string | null): boolean {
  return clearsRefusal(last, next) || (refusedAt !== null && next.state.name !== refusedAt);
}

/** The progress bar under the state line. */
export interface Bar {
  line: number;
  lines: number;
  failure: boolean;
}

/** The footer's state line: its words, its live role and the bar under it. */
export interface ControlsLine {
  text: string;
  failure: boolean;
  /** `TriangleAlert` and Unlock at the right. */
  alarm: boolean;
  /** The muted look of a line that answers no press ("Not started: <job>", `0128` UX notes 8.3). */
  muted?: boolean;
  /** Read out as an alert: an alarm, a lost job, a failure of the maker's own press. */
  alerts: boolean;
  bar: Bar | null;
}

/** What only the footer's own presses know (Send job..., a refused command). */
export interface OwnPress {
  /** Send job... runs: the counts line reads the chosen file. */
  sending: boolean;
  /** A refusal or failure of the maker's own press, until the next press or state change. */
  failure: Line | null;
}

export const NO_PRESS: OwnPress = { sending: false, failure: null };

const pressed = (line: Line): ControlsLine => ({ ...line, alarm: false, alerts: line.failure, bar: null });

function barOf(status: StatusMessage, line: Line): Bar | null {
  // A Home that waits for the local press carries no job: no "0 / 0 lines" bar.
  if (!hasProgress(status) || status.job === null) return null;
  const alarm = status.state.name === "Alarm";
  return { line: status.job?.line ?? 0, lines: status.job?.lines ?? 0, failure: alarm || line.failure };
}

/** The one state line of the Operations tab (Frage 262 A): the footer's own press first, then a
 * Send to machine press of the Output group, then the connector's job in the `0064` form;
 * `null` when there is nothing to say. */
export function controlsLine(entry: LinkEntry, own: OwnPress = NO_PRESS, stoppedText?: StoppedText): ControlsLine | null {
  if (own.sending && entry.sendingName !== null) {
    return pressed({ text: `Sending ${entry.sendingName}`, failure: false });
  }
  if (own.failure !== null && ownFailureBelow(entry, own) === null) return pressed(own.failure);
  if (entry.sendFailure !== null && !holdsJob(entry)) return pressed({ text: entry.sendFailure.text, failure: true });
  if (entry.pageSend !== null) return pressed({ text: withName("Sending ", entry.pageSend.name), failure: false });
  const status = entry.status;
  if (status === null) return null;
  // The name and size of this app's job only; a job of another app reads as plain "Ready".
  const id = status.job?.job_id ?? null;
  const held = entry.held !== null && (entry.held.jobId === null || entry.held.jobId === id) ? entry.held : null;
  if (entry.discarded && (status.state.name === "Idle" || ((entry.discarded === "Home" || entry.discarded === "Frame") && status.state.name === "Ready"))) {
    return { ...pressed({ text: `Not started: ${entry.discarded}`, failure: false }), muted: true };
  }
  // Another app's restart ended before its line: muted, it answers no press here (`specs/0118` W74).
  if (status.state.name === "Idle" && status.detail?.startsWith("Not started: Continue from line") === true) {
    return entry.stoppedHere ? null : { ...pressed({ text: status.detail, failure: false }), muted: true };
  }
  const line = jobStateLine(status, held, entry.session, countUnit(entry.controller), stoppedText);
  if (line === null) return null;
  const bar = barOf(status, line);
  if (entry.lost) return { text: "Connection lost", failure: true, alarm: false, alerts: false, bar };
  return { ...line, alarm: status.state.name === "Alarm", alerts: jobLineAlerts(status), bar };
}

/** The states in which the connector holds or waits for a job (`specs/0134` SS2). */
const HOLDING = ["Receiving", "Ready", "AwaitingLocalStart", "Running", "Paused"];

/** Whether the connector holds a job whose line a refused page send must not hide. */
function holdsJob(entry: LinkEntry): boolean {
  const status = entry.status;
  return !entry.lost && status !== null && status.job !== null && HOLDING.includes(status.state.name);
}

/** Which press says "<Stop|Pause> did not reach <connector>: it cannot be reached.": a Stop or
 * Pause through the cloud (`address` `cloud:<room>`) that failed while the connector holds a job
 * (`specs/yccg-cloud` ux-notes 22.2 S1); `null` otherwise. */
export function stopNotSent(
  kind: string,
  address: string,
  entry: LinkEntry,
  answer: { kind: string },
): "Stop" | "Pause" | null {
  if ((kind !== "stop" && kind !== "pause") || !address.startsWith("cloud:") || answer.kind !== "failed") return null;
  if (entry.status === null || entry.status.job === null || entry.status.job === undefined) return null;
  return kind === "stop" ? "Stop" : "Pause";
}

/** The footer send's "List full" while the connector holds a job: it reads under the job's line,
 * which stays (`specs/0132` UX notes section 5, `0134` P17); `null` when there is none. */
export function ownFailureBelow(entry: LinkEntry, own: OwnPress): string | null {
  const text = own.failure?.text ?? null;
  if (text !== null && own.failure?.below === true && entry.status !== null) return text;
  return text !== null && text === refusalText("ListFull", null) && holdsJob(entry) ? text : null;
}

/** What the footer's own send keeps as the held job: nothing while the connector holds a job
 * already, because the job it sent waits in the list and must not take the name of the current one. */
export function heldAfterSend(entry: LinkEntry, held: NonNullable<LinkEntry["held"]>): LinkEntry["held"] {
  return holdsJob(entry) ? null : held;
}

/** A page send's failure while the connector holds a job: it reads under the job's line, which
 * stays with its bar ("Waiting for the start at the machine", "Running"; `specs/0134` UX notes
 * section 6, P17); `null` when there is none or it is the line itself. */
export function sendFailureBelow(entry: LinkEntry): string | null {
  return entry.sendFailure !== null && holdsJob(entry) ? entry.sendFailure.text : null;
}

/** The job's name on the counts line (`0064` UX notes section 8): the job being sent, the job the
 * status carries, or the file a refusal of the maker's own press names; none once the connector
 * holds no job (dropped by an alarm, or a homing without a job). */
export function countsName(entry: LinkEntry, own: OwnPress = NO_PRESS): string | null {
  if (own.sending) return entry.sendingName;
  if (entry.pageSend !== null) return entry.pageSend.name;
  const held = entry.held;
  const job = entry.status?.job ?? null;
  // Another app's job names itself: the connector's name for it, with its sender (`0132` UX 1).
  if (job !== null) {
    if (held !== null && (held.jobId === null || held.jobId === job.job_id)) return held.name;
    return entry.status?.job_name || null;
  }
  if (held === null) return null;
  return held.jobId === null && own.failure !== null ? held.name : null;
}

/** The footer's one line while the toolbar cannot apply (UX notes section 8); `null` once paired
 * (or before the pairing was read). */
export function footerNotice(entry: LinkEntry, desktop: boolean): Line | null {
  if (!desktop) return { text: "Needs the desktop app", failure: false };
  if (entry.noStore) return { text: "No credential store on this computer", failure: true };
  // The connector answers without the profile's machine (`specs/0177` ux-notes 5.4).
  if (entry.link === "paired" && entry.machineError) {
    return errorLine(entry.machineError);
  }
  switch (entry.link) {
    case "key_changed":
      return { text: "This connector's key changed", failure: true };
    case "no_longer_paired":
      return { text: "No longer paired", failure: false };
    case "not_paired":
      return { text: "Not paired", failure: false };
    default:
      return null;
  }
}

/** When a press of `kind` stops being busy: the state it waits for (`specs/0127` UX notes
 * sections 6 and 7), or the time limit; Home's ends with the connector's answer, so Stop stays
 * pressable while homing (`specs/0118` M11). */
export const SETTLES: Record<
  Exclude<Busy, "test" | "pair" | "send">,
  { done: (s: StatusMessage | null) => boolean; ms: number }
> = {
  start: { done: () => true, ms: 0 },
  home: { done: () => true, ms: 0 },
  // The connector's answer ends the press; the status then drives the busy look (`specs/0118` W29).
  frame: { done: () => true, ms: 0 },
  // A pending pause is the connector's answer: from there the status drives Pause (`specs/0133`).
  // Also the end of a Resume whose restore failed: a failure stands again (S2b-C12). The hub starts a
  // Resume with no failure, so one that stands is the restore's or the retried hook's.
  resume: { done: (s) => (s?.state.name !== "Paused" && !pausePending(s)) || (s?.state.name === "Paused" && s.addon_failure != null), ms: 10_000 },
  // An owner's Resume without the add-on (`specs/qg91-machine-heads` criterion 53).
  resume_without_addons: { done: (s) => s?.state.name !== "Paused", ms: 3_000 },
  pause: { done: (s) => s?.state.name !== "Running" || pausePending(s), ms: 3_000 },
  stop: {
    done: (s) => !["Running", "Paused", "Homing", "Pulsing"].includes(s?.state.name ?? ""),
    ms: 8_000,
  },
  unlock: { done: (s) => s?.state.name !== "Alarm", ms: 5_000 },
};

/** The words the hidden status says once after a homing ended (W7): "Idle" or the Ready line. */
export function afterHoming(before: StatusMessage | null, now: StatusMessage | null, held: LinkEntry["held"]): string | null {
  if (before?.state.name !== "Homing" || now === null || now.state.name === "Homing") return null;
  if (now.state.name === "Idle") return "Idle";
  if (now.state.name === "Ready") return jobStateLine(now, held)?.text ?? "Ready";
  return null;
}
