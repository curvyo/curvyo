// The texts and bounds of the Continue bar (`specs/x0k2-continue-job` ux-notes 5, 7, 16): which
// entry a step back names, when Earlier and Later are greyed, the question and the action. Pure, so
// the tests load it without a bundler; the connector's `entry_points` are the only input.
import { formatCount } from "./connectorText.ts";
import { NO_WORKPIECE, type WorkpieceState, workpieceFields } from "./continueWorkpiece.ts";
import { NO_TOOL, type ToolRun } from "./continueTool.ts";
import { type EntryPoint, type ListCall, type ListEntry, restartAt } from "./jobList.ts";

/** The open flow of this app: one interrupted job, and how many entries back from the proposed one. */
export interface Flow {
  profileId: string;
  address: string;
  /** The page's machine family key: whose safety checklist a start shows. */
  family: string;
  jobId: string;
  /** A mill asks for an entry; a laser continues at the exact line (ux-notes 5). */
  mill: boolean;
  /** 0 is the proposed entry, 1 the point before it, and so on. */
  back: number;
  /** The Workpiece step: the kept "Workpiece moved" press and the confirm (slice 2). */
  workpiece: WorkpieceState;
  /** The Tool step: New tool and its measurement (slice 3). */
  tool: ToolRun;
  /** A reference step is open: the marker shows, no head ring is drawn and Focus point is greyed (X28, X49). */
  referenceOpen: boolean;
}

/** The presses of an interrupted entry that say something about the machine, kept in this app until
 * Start or until the entry leaves the list (ux-notes 1, X29). The confirms are not kept (X22). */
export interface Kept {
  moved: boolean;
  tool: ToolRun;
}

/** A flow that begins, with what was kept for its entry. */
export function beginFlow(next: Omit<Flow, "back" | "workpiece" | "tool" | "referenceOpen">, kept: Kept | undefined): Flow {
  return {
    ...next,
    back: 0,
    referenceOpen: false,
    workpiece: { ...NO_WORKPIECE, moved: kept?.moved ?? false },
    // A measurement starts again at its first row after a reopen, also one that had finished.
    tool: kept?.tool.pressed ? { ...NO_TOOL, pressed: true, scenario: kept.tool.scenario, total: kept.tool.total } : NO_TOOL,
  };
}

/** The entry points of a row, the proposed one first. */
export function entryPoints(row: ListEntry): EntryPoint[] {
  return row.entry_points ?? [];
}

/** Whether the job has a map: only then Earlier and Later have points to step to (criterion 10). */
export function hasMap(row: ListEntry): boolean {
  return entryPoints(row).some((point) => point.operation != null);
}

/** The point `back` steps before the proposed one; the last one when `back` runs past; `null` when
 * the row offers none. */
export function chosenPoint(row: ListEntry, back: number): EntryPoint | null {
  const points = entryPoints(row);
  return points.length === 0 ? null : points[Math.max(0, Math.min(points.length - 1, back))];
}

/** The line a continue begins at: the chosen point, else the row's one line. */
export function entryLine(row: ListEntry, back: number): number {
  return chosenPoint(row, back)?.line ?? restartAt(row);
}

/** The Entry group's name: "Pass 3 of 5, Pocket 2", "Line 1,180 of 4,000" without a map. */
export function entryName(row: ListEntry, back: number): string {
  const point = chosenPoint(row, back);
  if (point?.operation != null && point.pass != null && point.passes != null) {
    return `Pass ${point.pass} of ${point.passes}, ${point.operation}`;
  }
  return `Line ${formatCount(entryLine(row, back))} of ${formatCount(row.lines)}`;
}

/** Why Earlier is greyed, `null` when it steps. */
export function earlierCause(row: ListEntry, back: number): string | null {
  const points = entryPoints(row);
  if (back < points.length - 1) return null;
  // A tool change before the earliest point: the bound is the tool's first cut (criterion 4).
  return points[points.length - 1]?.after_change === true ? "At the first cut of this tool" : "At the start of the job";
}

/** Why Later is greyed, `null` when it steps. */
export function laterCause(back: number): string | null {
  return back <= 0 ? "At the proposed entry" : null;
}

/** The name cut at 40 characters, as "Start <name>". */
function shortName(name: string): string {
  return name.length > 40 ? `${name.slice(0, 37)}...` : name;
}

/** The Start group's question: "Continue sign.gcode from line 1,234 of 4,000?". */
export function continueQuestion(row: ListEntry, line: number): string {
  return `Continue ${shortName(row.name)} from line ${formatCount(line)} of ${formatCount(row.lines)}?`;
}

/** The Start group's action: "Continue from line 1,234". */
export function continueAction(line: number): string {
  return `Continue from line ${formatCount(line)}`;
}

/** The Start action's accessible name, which holds its label: "Continue from line 1,234, sign.gcode". */
export function continueActionName(row: ListEntry, line: number): string {
  return `${continueAction(line)}, ${row.name}`;
}

/** What a continue carries of the open flow: the confirmed offset or reference and whether a new
 * tool was measured (`ContinueJob`'s optional fields; absent means nothing was confirmed). */
export interface Confirms {
  workpiece: WorkpieceState;
  measured: boolean;
}

/** The press that continues `row` at `line`: a connector that sent no `entry_points` and no tool
 * need is an old one and takes the old `restart`; a new one takes `continue` with what the owner
 * confirmed. */
export function continueCall(row: ListEntry, line: number, confirms?: Confirms): ListCall {
  // A reference point or a tool need exists only on a connector that knows `ContinueJob`.
  if (entryPoints(row).length === 0 && row.tool_need == null && row.reference == null) return { kind: "restart", jobId: row.job_id, line };
  return {
    kind: "continue",
    jobId: row.job_id,
    line,
    ...(confirms === undefined ? {} : workpieceFields(confirms.workpiece.confirm)),
    ...(confirms?.measured === true ? { tool: "measured" as const } : {}),
  };
}

/** Continue job's tooltip. */
export const CONTINUE_LABEL = "Continue job";

/** Continue job's accessible name: "Continue sign.gcode". */
export function continueName(row: ListEntry): string {
  return `Continue ${row.name}`;
}

/** The safety checklist's action name: "Confirm and start: continue from line 1,234". */
export function confirmActionName(line: number): string {
  return `Confirm and start: continue from line ${formatCount(line)}`;
}

/** Whether the flow still has its row: listed and interrupted. Else it ends without sending. */
export function flowHolds(row: ListEntry | undefined): boolean {
  return row !== undefined && row.interrupted_at != null;
}

/** The 400 ms in which a control ignores presses after it appeared (`specs/0118` W69, ux-notes 2):
 * `appearedAt` is when the control came into the bar, `pressedAt` the press, both on the same clock.
 * A control that has not appeared, or was pressed within the guard, does not take the press. */
export function guardOpen(appearedAt: number | null, pressedAt: number, guardMs: number): boolean {
  return appearedAt !== null && pressedAt - appearedAt >= guardMs;
}
