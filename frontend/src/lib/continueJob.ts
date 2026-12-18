// The texts and bounds of the Continue bar (`specs/x0k2-continue-job` ux-notes 5, 7, 16): which
// entry a step back names, when Earlier and Later are greyed, the question and the action. Pure, so
// the tests load it without a bundler; the connector's `entry_points` are the only input.
import { formatCount } from "./connectorText.ts";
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

/** The press that continues `row` at `line`: a connector that sent no `entry_points` is an old one
 * and takes the old `restart`; a new one always sends at least one point and takes `continue`. */
export function continueCall(row: ListEntry, line: number): ListCall {
  return entryPoints(row).length === 0 ? { kind: "restart", jobId: row.job_id, line } : { kind: "continue", jobId: row.job_id, line };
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
