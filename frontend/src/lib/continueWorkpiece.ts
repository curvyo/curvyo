// The Workpiece step's state of the Continue bar (`specs/x0k2-continue-job` slice 2, ux-notes 2, 3, 11;
// criteria 11 to 15): the form, words, axes and shift of the step for a row. Pure, so the tests load it
// without a bundler; the connector's row and the last status are the only input. The connector
// checks every rule again at Start, so these words and the connector's cannot disagree on a fact.
import { type StatusMessage, controllerWord } from "./connectorText.ts";
import { type ListEntry, type OffsetChange } from "./jobList.ts";
import { POSITION_UNKNOWN } from "./machineControls.ts";

/** One head position or offset is "the same" within this many mm (criteria 14, 15; `turn::SAME`). */
export const SAME_MM = 0.01;

/** What the owner confirmed in the Workpiece step; lives with the open flow (ux-notes 1, X22). */
export interface WorkpieceConfirm {
  /** A mill: the work offset (x, y, z) the owner confirmed with "Workpiece is set up". */
  offset: [number, number, number] | null;
  /** A laser: the head's machine XY at the reference confirm (reference 1 of a two-point step). */
  at: [number, number] | null;
  /** A two-point step: the head's machine XY at "Head is on 2"; `null` until then. */
  second?: [number, number] | null;
  /** The step has two points: the head guard applies to the latest confirm only (ux-notes 11, X32). */
  pair?: boolean;
  /** A mill's pair: Z is set at the machine, so a change of the offset's Z clears nothing (criterion 40, adrs X16). */
  mill?: boolean;
  /** The controller's work offset when the reference was confirmed: a change of it clears the confirm. */
  seen: [number, number, number] | null;
}

export const NO_CONFIRM: WorkpieceConfirm = { offset: null, at: null, seen: null };

/** Why the step is open: the word it shows and Start's greyed cause. */
export type WorkpieceWord =
  | "Reference 1 set"
  | "Work offset changed"
  | "Workpiece moved"
  | "Position unknown"
  | "Head moved from the reference point"
  | "Workpiece set up"
  | "Reference set";

/** The form of the step; `null` when it shows nothing. */
export interface WorkpieceStep {
  /** The step kind: a mill sets the zero again, a laser jogs to the reference point. */
  kind: "mill" | "reference";
  /** "done" with a button beside it (laser, nothing asked), "open" asks for the confirm, "confirmed" is answered. */
  state: "in_place" | "open" | "confirmed";
  /** The open word, the done word or `null` for "Workpiece in place". */
  word: string | null;
  /** The changed axes of an open step, each as "X 10.000 → 12.500". */
  axes: string[];
  /** The reference point of an open laser step, work XY. */
  reference: [number, number] | null;
  /** The shift of the head's terms: of a stored map ("in_place") or of the confirm ("confirmed"). */
  shift: [number, number] | null;
  /** A two-point step: the marks' work XY, reference 1 then 2 (slice 6); empty for one point. */
  references?: [number, number][];
  /** The mark whose confirm is next (0 or 1); the marker shows it in the accent colour. */
  next?: number;
  /** The turn of the map in degrees as read on the page (counter-clockwise positive; machine XY on a frame that is not
   * mirrored); `null` for none. */
  degrees?: number | null;
  /** The step failed: the connector's or the distance check's words, both confirms were cleared. */
  failed?: boolean;
  /** A mill pair's step that opened by itself (offset changed, position unknown): Workpiece is set up and
   * Workpiece moved are offered side by side; Workpiece moved turns it into Head is on 1 (ux-notes 2, X38). */
  setUp?: boolean;
  /** With `setUp`: Workpiece moved was pressed already, so only Workpiece is set up is offered. */
  movedDone?: boolean;
}

/** The kept presses and the confirm of one flow. */
export interface WorkpieceState {
  /** "Workpiece moved" was pressed for this entry (kept until Start, ux-notes X29). */
  moved: boolean;
  confirm: WorkpieceConfirm;
  /** Why the confirm of this flow was cleared last, until it is given again: a step word or a refusal's words. */
  cleared: string | null;
  /** A tool of this flow was measured: the Z of the Jog tab's own write is the new reference (X25). */
  measured: boolean;
  /** The job's sensor holds the tool length: a Z change stays the owner's (adrs X7). */
  sensor: boolean;
  /** The page's laser machine has a mirrored frame (origin top left or bottom right): the turn word
   * is read as seen on the page, so a turn counter-clockwise in machine XY reads clockwise (X56). */
  mirrored?: boolean;
}

export const NO_WORKPIECE: WorkpieceState = { moved: false, confirm: NO_CONFIRM, cleared: null, measured: false, sensor: false };

/** Whether a machine's frame is the mirror of the page's: a laser whose origin corner is top left or bottom
 * right. A CNC page is never mirrored (its view is the machine's). `corner` is the Jog view's origin. */
export function pageMirrored(corner: string | null | undefined, cnc: boolean): boolean {
  return !cnc && (corner === "top_left" || corner === "bottom_right");
}

/** A number as the step shows it: three decimals, the minus sign as U+2212. */
export function mmShown(value: number): string {
  const rounded = Math.round(value * 1000) / 1000;
  const text = Math.abs(rounded).toFixed(3);
  return rounded < 0 ? `−${text}` : text;
}

/** One changed axis: "X 10.000 → 12.500". */
export function axisText(change: OffsetChange): string {
  return `${change.axis} ${mmShown(change.old)} → ${mmShown(change.new)}`;
}

/** The changes the step asks about: the Z of this flow's own measurement is no change on a job
 * without a sensor (ux-notes 11, X25). */
export function askedChanges(row: ListEntry, state: WorkpieceState): OffsetChange[] {
  const changes = row.offset_change ?? [];
  return state.measured && !state.sensor ? changes.filter((c) => c.axis !== "Z") : changes;
}

/** Whether the offset the connector keeps as the cause with no step: a job in a work system other
 * than G54 (adrs X6, 2026-12-23): the confirm is refused there, so no step is drawn. */
export function causeOnly(row: ListEntry): boolean {
  return row.restart_cause === "Work offset changed";
}

/** The shift "Shift X 1.240, Y −0.380 mm" of the head's terms; `null` within 0.01 mm. */
export function shiftText(shift: [number, number] | null): string | null {
  if (shift === null || shift.every((v) => Math.abs(v) <= SAME_MM)) return null;
  return `Shift X ${mmShown(shift[0])}, Y ${mmShown(shift[1])} mm`;
}

/** The shift a reference confirm makes, `m - (p + run_offset)` (adrs X11); `null` when the row does
 * not say where the point stood. */
export function confirmShift(row: ListEntry, at: [number, number]): [number, number] | null {
  if (row.reference == null || row.run_offset == null) return null;
  return [at[0] - (row.reference[0] + row.run_offset[0]), at[1] - (row.reference[1] + row.run_offset[1])];
}

/** One point or offset is "the same" for the distance check within this many mm (`MATCH` of `turn.rs`). */
export const MATCH_MM = 0.5;

/** The map two confirmed points make: the turn in degrees (as measured) and the shift of the
 * midpoint, or the spec's words when the distances differ by more than 0.5 mm (criterion 29). The
 * connector computes the same at Start; this is the preview the step shows. */
export function pairMap(
  then: [[number, number], [number, number]],
  now: [[number, number], [number, number]],
): { degrees: number; shift: [number, number] } | { error: string } {
  const a: [number, number] = [then[1][0] - then[0][0], then[1][1] - then[0][1]];
  const b: [number, number] = [now[1][0] - now[0][0], now[1][1] - now[0][1]];
  // oxlint-disable-next-line no-restricted-properties -- preview text; the connector computes the stored map (ADR vtqk decision 7)
  const la = Math.hypot(a[0], a[1]);
  // oxlint-disable-next-line no-restricted-properties -- preview text; the connector computes the stored map (ADR vtqk decision 7)
  const lb = Math.hypot(b[0], b[1]);
  const apart = lb - la;
  if (Math.abs(apart) > MATCH_MM) {
    return { error: `The points are ${Math.abs(apart).toFixed(2)} mm ${apart > 0 ? "further apart" : "closer together"} than the marks` };
  }
  const cos = (a[0] * b[0] + a[1] * b[1]) / (la * lb);
  const sin = (a[0] * b[1] - a[1] * b[0]) / (la * lb);
  // The angle as measured: the connector decides whether the turn is too small to matter for the lines it moves.
  // oxlint-disable-next-line no-restricted-properties -- preview text; the connector computes the stored map (ADR vtqk decision 7)
  const degrees = (Math.atan2(sin, cos) * 180) / Math.PI;
  const mid = (p: [[number, number], [number, number]], i: number) => (p[0][i] + p[1][i]) / 2;
  return { degrees, shift: [mid(now, 0) - mid(then, 0), mid(now, 1) - mid(then, 1)] };
}

/** The map as the step says it: "Shift X 1.240, Y −0.380 mm, turned 0.42° counter-clockwise"; `null` for none. */
export function mapText(shift: [number, number] | null, degrees: number | null | undefined): string | null {
  const moved = shiftText(shift);
  const turned = degrees == null || Math.abs(degrees) < 0.005 ? null : `turned ${Math.abs(degrees).toFixed(2)}° ${degrees > 0 ? "counter-clockwise" : "clockwise"}`;
  if (turned === null) return moved;
  // A turn that left the midpoint where it was says only the turn (X55).
  return moved === null ? `${turned[0].toUpperCase()}${turned.slice(1)}` : `${moved}, ${turned}`;
}

/** The degrees of a stored map's turn, `null` for a pure shift. */
export function turnDegrees(turn: { cos: number; sin: number } | undefined): number | null {
  if (turn === undefined) return null;
  // oxlint-disable-next-line no-restricted-properties -- preview text; the connector computes the stored map (ADR vtqk decision 7)
  const degrees = (Math.atan2(turn.sin, turn.cos) * 180) / Math.PI;
  return Math.abs(degrees) < 0.005 ? null : degrees;
}

/** The words of a refusal that clears both confirms and shows the step as failed (criteria 29, 32). */
export function isFailureWord(word: string | null): boolean {
  return word !== null && (word.startsWith("Cannot turn") || word.startsWith("The job is turned") || word.startsWith("Cannot shift") || word.startsWith("The points are") || /^The (turned|shifted) job leaves the travel/.test(word));
}

/** The two hand-set points of a laser row as work XY, `null` unless both are set and the frame is known. */
export function pairWork(row: ListEntry): [[number, number], [number, number]] | null {
  const refs = row.references;
  const offset = row.run_offset;
  if (refs == null || refs.length !== 2 || refs[0] == null || refs[1] == null || offset == null) return null;
  return [
    [refs[0][0] - offset[0], refs[0][1] - offset[1]],
    [refs[1][0] - offset[0], refs[1][1] - offset[1]],
  ];
}

/** The two hand-set points as the connector kept them, machine XY; only called on a row `pairWork` accepts. */
function thenOf(row: ListEntry): [[number, number], [number, number]] {
  const [first, second] = row.references ?? [];
  return [first ?? [0, 0], second ?? [0, 0]];
}

/** The work offset of a status when it has one. */
function liveOffset(status: StatusMessage | null | undefined): [number, number, number] | null {
  return status?.work_offset ?? null;
}

function sameOffset(a: [number, number, number], b: [number, number, number], xyOnly = false): boolean {
  return a.every((v, i) => (xyOnly && i === 2) || Math.abs(v - b[i]) <= SAME_MM);
}

/** The step for `row`, `null` when it shows nothing: a mill whose offset is unchanged, a job whose
 * offset the connector keeps as a cause, a laser whose connector sent no reference point (an older
 * connector drops the confirm, so the step is not offered). */
export function workpieceStep(row: ListEntry, mill: boolean, state: WorkpieceState): WorkpieceStep | null {
  if (causeOnly(row)) return null;
  // The word is read on the page: a mirrored machine frame turns it round (the shift and the log stay in machine XY).
  const seen = (degrees: number | null): number | null => (degrees === null || state.mirrored !== true ? degrees : -degrees);
  const own = askedChanges(row, state);
  const pair = pairWork(row);
  // A mill whose job cut its two reference spots is found by them, like a laser's pair (criterion 40, adrs X16).
  const millPair = mill && pair !== null;
  // Z is set again at the machine once the two-point step is open, so its change asks nothing then and shows
  // in the done form; before that, and on a sensor job (the length is inside the offset), Z is the owner's.
  // The connector takes a Z change the same way: only with both confirms (`workpiece.rs`).
  const moved = state.moved || state.confirm.at !== null;
  const zOwn = millPair ? own.filter((c) => c.axis === "Z") : [];
  const asked = millPair && moved && !state.sensor ? own.filter((c) => c.axis !== "Z") : own;
  const axes = asked.map(axisText);
  // A machine without homing lost its position: the step opens by itself, also with an unchanged offset (criterion 20).
  const unknown = row.restart_cause === POSITION_UNKNOWN;
  if (mill && state.confirm.offset !== null) return { kind: "mill", state: "confirmed", word: "Workpiece set up", axes, reference: null, shift: null };
  if (mill && !millPair) {
    if (asked.length === 0 && !unknown) return null;
    const open = state.cleared ?? (unknown ? POSITION_UNKNOWN : "Work offset changed");
    return { kind: "mill", state: "open", word: open, axes, reference: null, shift: null };
  }
  if (row.reference == null && pair === null) return null;
  const single = row.reference ?? null;
  const reference: [number, number] = pair !== null ? pair[0] : [single?.[0] ?? 0, single?.[1] ?? 0];
  const marks = pair === null ? { references: [reference], next: 0 } : { references: pair, next: state.confirm.at === null ? 0 : 1 };
  if (pair !== null && state.confirm.at !== null) {
    const second = state.confirm.second ?? null;
    if (second === null) {
      return { kind: "reference", state: "open", word: state.cleared ?? "Reference 1 set", axes: [], reference, shift: null, ...marks, degrees: null };
    }
    const map = pairMap(thenOf(row), [state.confirm.at, second]);
    if ("error" in map) return { kind: "reference", state: "open", word: map.error, axes: [], reference, shift: null, ...marks, next: 0, degrees: null, failed: true };
    // A sensor job's Z stays the owner's: the connector refuses it after both confirms, so the step asks again.
    if (millPair && state.sensor && zOwn.length > 0) {
      return { kind: "reference", state: "open", word: "Work offset changed", axes, reference, shift: null, ...marks, next: 0, degrees: null, setUp: true, movedDone: true };
    }
    // The Z written at the machine is the new Z reference; the done form says it (ux-notes 11).
    const z = millPair ? zOwn.map(axisText) : [];
    return { kind: "reference", state: "confirmed", word: "Reference set", axes: z, reference, shift: map.shift, ...marks, degrees: map.degrees === 0 ? null : seen(map.degrees) };
  }
  if (pair === null && state.confirm.at !== null) {
    return { kind: "reference", state: "confirmed", word: "Reference set", axes: [], reference, shift: confirmShift(row, state.confirm.at), ...marks, degrees: null };
  }
  const word: string | null = state.cleared ?? (unknown ? POSITION_UNKNOWN : asked.length > 0 ? "Work offset changed" : state.moved ? "Workpiece moved" : null);
  if (word === null) {
    return { kind: "reference", state: "in_place", word: null, axes: [], reference, shift: row.turn?.shift ?? null, ...marks, degrees: seen(turnDegrees(row.turn?.turn)) };
  }
  return {
    kind: "reference",
    state: "open",
    word,
    axes,
    reference,
    shift: null,
    ...marks,
    degrees: null,
    ...(isFailureWord(word) ? { failed: true } : {}),
    ...(millPair && !state.moved ? { setUp: true } : {}),
  };
}

/** Start's greyed cause from the step, `null` when it waits for nothing ("Workpiece in place" and
 * a confirmed step never grey Start). */
export function workpieceCause(step: WorkpieceStep | null): string | null {
  return step !== null && step.state === "open" ? step.word : null;
}

/** Why a confirm of the head or the offset is cleared by the status now, `null` when it holds
 * (criterion 15): the head more than 0.01 mm from where it was confirmed, or the offset changed
 * after the confirm. */
export function clearedBy(confirm: WorkpieceConfirm, status: StatusMessage | null | undefined, noHome = false): WorkpieceWord | null {
  const live = liveOffset(status);
  // Without homing the confirm is the position: a reset keeps G54 and the head, so the alarm of the
  // reset is what breaks it (review 2026-12-23; the connector drops its "Position unknown" at Start).
  if (noHome && confirmGiven(confirm) && status?.state.name === "Alarm") return "Position unknown";
  if (confirm.offset !== null && live !== null && !sameOffset(confirm.offset, live)) return "Work offset changed";
  if (confirm.at !== null) {
    if (confirm.seen !== null && live !== null && !sameOffset(confirm.seen, live, confirm.mill === true)) return "Work offset changed";
    // Only the latest confirm is guarded: jogging from reference 1 to reference 2 clears nothing (X32).
    const latest = confirm.pair === true ? (confirm.second ?? null) : confirm.at;
    const head = status?.machine_position ?? null;
    if (latest !== null && head !== null && (Math.abs(head[0] - latest[0]) > SAME_MM || Math.abs(head[1] - latest[1]) > SAME_MM)) {
      return "Head moved from the reference point";
    }
  }
  return null;
}

/** What is left of `confirm` after `why` cleared it: the head leaving reference 2 clears confirm 2 only,
 * anything else clears both (ux-notes 11, criterion 28). */
export function afterClear(confirm: WorkpieceConfirm, why: string): WorkpieceConfirm {
  return why === "Head moved from the reference point" && confirm.pair === true && confirm.second != null ? { ...confirm, second: null } : NO_CONFIRM;
}

/** Whether "Head is on the point" reads the head now: greyed "Machine is moving" while it moves
 * (a jog reports Idle only when it ends), with the Take head position causes of `0118`. */
export function confirmCause(status: StatusMessage | null | undefined): string | null {
  if (status === null || status === undefined) return "No position from the machine";
  const word = controllerWord(status);
  const name = status.state.name;
  if (name === "Running" || name === "Homing" || name === "Jogging" || name === "Framing" || name === "Focusing" || name === "Pulsing" || word === "Jog") {
    return "Machine is moving";
  }
  if (word !== null) return `Controller state: ${word}`;
  if (name !== "Idle" && name !== "Done" && name !== "Ready") return "Machine is moving";
  if (status.machine_position == null) return "No position from the machine";
  return null;
}

/** The confirm of "Workpiece is set up": the controller's work offset now; `null` while unknown. */
export function setUpConfirm(status: StatusMessage | null | undefined): WorkpieceConfirm | null {
  const offset = liveOffset(status);
  return offset === null ? null : { offset, at: null, seen: null };
}

/** The confirm of "Head is on the point": the head's machine XY of an Idle status; `null` while moving. */
export function referenceConfirm(status: StatusMessage | null | undefined, pair = false, mill = false): WorkpieceConfirm | null {
  if (confirmCause(status) !== null || status?.machine_position == null) return null;
  return {
    offset: null,
    at: [status.machine_position[0], status.machine_position[1]],
    seen: liveOffset(status),
    ...(pair ? { pair: true, second: null } : {}),
    ...(mill ? { mill: true } : {}),
  };
}

/** "Head is on 2": the second press of a two-point step, the head's machine XY added to `confirm`; `null` while moving. */
export function secondConfirm(confirm: WorkpieceConfirm, status: StatusMessage | null | undefined): WorkpieceConfirm | null {
  if (confirmCause(status) !== null || status?.machine_position == null) return null;
  return { ...confirm, second: [status.machine_position[0], status.machine_position[1]] };
}

/** Which "Head is on N" the open step offers: 1 until the first press of a two-point step, then 2; `null` for one point. */
export function headOnIndex(step: WorkpieceStep | null): 1 | 2 | null {
  if (step === null || step.kind !== "reference" || step.state !== "open" || step.setUp === true || (step.references?.length ?? 0) !== 2) return null;
  return step.next === 1 ? 2 : 1;
}

/** Whether the owner gave the confirm of the step: the offset of a mill, the head's place on a laser. */
export function confirmGiven(confirm: WorkpieceConfirm): boolean {
  return confirm.offset !== null || (confirm.at !== null && (confirm.pair !== true || confirm.second != null));
}

/** Whether the reference marker shows and the head ring stays off (X28): the laser step is open. */
export function referenceOpen(step: WorkpieceStep | null): boolean {
  return step !== null && step.kind === "reference" && step.state === "open";
}

/** What `ContinueJob` carries of the Workpiece step: the confirmed offset of a mill, the confirmed
 * head XY of a laser. Nothing when nothing was confirmed. */
export function workpieceFields(
  confirm: WorkpieceConfirm,
): { workpiece?: [number, number, number]; references?: [number, number][] } {
  if (confirm.offset !== null) return { workpiece: confirm.offset };
  if (confirm.at !== null && confirm.second != null) return { references: [confirm.at, confirm.second] };
  if (confirm.at !== null && confirm.pair !== true) return { references: [confirm.at] };
  return {};
}

/** The accessible description of the open step: the changed axes, or the reference point in work
 * coordinates (ux-notes 12). */
export function workpieceDescription(step: WorkpieceStep): string {
  const marks = step.references ?? [];
  if (step.state === "open" && marks.length === 2) {
    const at = (p: [number, number]) => `X ${mmShown(p[0])}, Y ${mmShown(p[1])}`;
    return `${step.word}. Reference 1 ${at(marks[0])}; reference 2 ${at(marks[1])}`;
  }
  if (step.state === "open" && step.reference !== null) {
    return `${step.word}. Reference point X ${mmShown(step.reference[0])}, Y ${mmShown(step.reference[1])}`;
  }
  const word = step.word ?? "Workpiece in place";
  const shift = mapText(step.shift, step.degrees);
  const parts = [...(shift === null ? [] : [shift]), ...(step.axes.length === 0 ? [] : [step.axes.join(", ")])];
  return parts.length === 0 ? word : `${word}. ${parts.join(". ")}`;
}
