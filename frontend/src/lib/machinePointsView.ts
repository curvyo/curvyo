/**
 * The Jog tab's points list (`specs/3q0n-machine-setup-and-jog` slice 4c, UX notes section 7): the
 * session's view of the rows, the words of a coordinate line, the fold of unset work zeros and the
 * first cause that greys an action. Pure, so it is tested without a window; the rules (Go to's
 * legs, the travel, the locks, the bytes) are Rust's.
 */
import type { LinkEntry } from "./connectorLink.ts";
import { jogCause } from "./machineControls.ts";

/** One controller row as the session draws it. */
export interface PointRow {
  key: string;
  group: "zero" | "temp" | "stored";
  name: string;
  /** X, Y and Z in machine millimetres; `null` for an axis the controller did not print. */
  coords: [number | null, number | null, number | null];
  answered: boolean;
  active: boolean;
  /** A work zero that is zero on every axis and not active: the list folds it. */
  unset: boolean;
  /** The lock words of a locked row. */
  lock: string | null;
}

export interface OwnRow {
  index: number;
  name: string;
  coords: [number | null, number | null, number | null];
  /** The eye is on: the point's cross is drawn on the laser page (`specs/0140-laser-positioning` LP14). */
  shown: boolean;
}

export interface PointsView {
  available: boolean;
  z: boolean;
  /** A mill: Lower Z is offered after a Go to a point with a Z. */
  mill: boolean;
  read: boolean;
  read_at_ms: number | null;
  homing_off: boolean;
  home_first: boolean;
  active_lock: string | null;
  rows: PointRow[];
  own: OwnRow[];
  own_full: boolean;
  go_cause: string | null;
}

/** The legs of a Go to as the session computed them, or why there are none. */
export interface GoAnswer {
  legs: unknown[] | null;
  z_up: boolean;
  error: string | null;
}

export const HOMING_OFF_NOTE = "Homing is off: points are measured from where the machine was switched on";

export function decodePoints(json: string): PointsView | null {
  try {
    const view = JSON.parse(json) as PointsView | null;
    return view !== null && view.available === true ? view : null;
  } catch {
    return null;
  }
}

export function decodeGo(json: string): GoAnswer {
  try {
    const answer = JSON.parse(json) as GoAnswer | null;
    if (answer !== null && typeof answer === "object") return answer;
  } catch {
    // Fall through.
  }
  return { legs: null, z_up: false, error: "Not available" };
}

/** A coordinate: three decimals, the minus as U+2212 (UX 7.4); "—" for what was not printed. */
export function coordText(value: number | null): string {
  return value === null ? "—" : value.toFixed(3).replace("-", "−");
}

/** "X 40.000 Y 60.000 Z −42.150"; Z only where the machine has one. */
export function coordsText(coords: [number | null, number | null, number | null], z: boolean): string {
  const axes: [string, number | null][] = [
    ["X", coords[0]],
    ["Y", coords[1]],
  ];
  if (z) axes.push(["Z", coords[2]]);
  return axes.map(([name, value]) => `${name} ${coordText(value)}`).join(" ");
}

/** "Read at 14:05", or "Not read" before a read. */
export function readLabel(view: PointsView, clock: (ms: number) => string): string {
  return view.read && view.read_at_ms !== null ? `Read at ${clock(view.read_at_ms)}` : "Not read";
}

/** The work zeros that are shown as rows and the ones folded into one row (UX 7.4). */
export function foldRows(rows: PointRow[]): { shown: PointRow[]; folded: PointRow[]; label: string } {
  const folded = rows.filter((r) => r.group === "zero" && r.unset);
  const shown = rows.filter((r) => r.group === "zero" && !r.unset);
  return { shown, folded, label: foldLabel(folded.map((r) => Number(r.key.slice(1)))) };
}

/** "G56 to G59 · not set", "G55, G57 to G59 · not set". */
export function foldLabel(numbers: number[]): string {
  const parts: string[] = [];
  let start = 0;
  while (start < numbers.length) {
    let end = start;
    while (end + 1 < numbers.length && numbers[end + 1] === numbers[end] + 1) end += 1;
    parts.push(end > start ? `G${numbers[start]} to G${numbers[end]}` : `G${numbers[start]}`);
    start = end + 1;
  }
  return parts.length === 0 ? "" : `${parts.join(", ")} · not set`;
}

/** What an action of a row needs besides the connection (UX 7.10). */
export type ActionKind = "go" | "set" | "make-active" | "clear" | "read";

/**
 * Why an action is greyed, the first cause that applies: the connection and job causes of the pad,
 * then "Going to <name>" while a path runs, then the action's own (Home first, Set a Change height
 * first, Not read). `null` when it is offered. A lock does not grey: it replaces the cell.
 */
export function pointCause(
  entry: LinkEntry,
  view: PointsView,
  action: ActionKind,
  options: { going: string | null; answered: boolean; stored: boolean },
): string | null {
  const base = jogCause(entry, options.going !== null);
  if (base !== null) return base;
  if (options.going !== null) return `Going to ${options.going}`;
  if (action === "read") return null;
  if (action === "go") {
    if (view.home_first) return "Home first";
    if (view.go_cause !== null) return view.go_cause;
    if (!options.answered) return "Not read";
    return null;
  }
  if (action === "set" && options.stored && view.home_first) return "Home first";
  return null;
}

/** The sentence under a failed Go to (UX 7.9). */
export function goFailure(name: string, words: string): string {
  const text = words.trim().replace(/\.$/, "");
  return `Go to ${name} stopped: ${text}.`;
}

/** A failure of Go to position: it shows in the Move section, not under the points. */
export function isPositionFailure(text: string | null): boolean {
  return text?.startsWith("Go to position stopped") === true;
}

/** The sentence of a write that did not go out. */
export function writeFailure(key: string, outcome: { result: string; text?: string }): string | null {
  switch (outcome.result) {
    case "written":
      return null;
    case "locked":
      return `${key} locked, not written.`;
    case "refused":
      return `${key}: ${outcome.text ?? "refused"}.`;
    default:
      return `${key} was not written.`;
  }
}

/** The own point to add: the name field's start and the head's place as the fields' start. */
export function addDefaults(count: number, at: [number, number, number] | null | undefined): { name: string; x: string; y: string; z: string } {
  const text = (v: number | undefined) => (v === undefined ? "" : v.toFixed(3));
  return { name: `Point ${count + 1}`, x: text(at?.[0]), y: text(at?.[1]), z: text(at?.[2]) };
}

/** A typed number of the add line or the axis line; `null` for text that is no number. */
export function parseMm(text: string): number | null {
  const trimmed = text.trim().replace("−", "-");
  if (trimmed === "" || !/^-?\d+(\.\d+)?$/.test(trimmed)) return null;
  const value = Number(trimmed);
  return Number.isFinite(value) ? value : null;
}

/** Why the Add point tick is greyed: "Needs a name" or "Needs X and Y". */
export function addCause(name: string, x: string, y: string): string | null {
  if (name.trim() === "") return "Needs a name";
  if (parseMm(x) === null || parseMm(y) === null) return "Needs X and Y";
  return null;
}
