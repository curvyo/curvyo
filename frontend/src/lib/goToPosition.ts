/**
 * The Jog tab's Go to position row (`specs/kf5v`, UX notes): the session's view of the typed
 * fields, the words of the footer while it moves, and what the fields remember for the session.
 * Pure, so it is tested without a window; every rule (the legs, the travel, the refusals) is the
 * session's (`position_legs`).
 */

/** One leg as the host takes it; the axes are machine millimetres, absent when the axis stays. */
export interface PositionLeg {
  x?: number;
  y?: number;
  z?: number;
  feed: number;
}

/** What the session says of the row for the typed texts and the last status. */
export interface GoView {
  available: boolean;
  /** The Z field is drawn. */
  z: boolean;
  /** The refusal of each field's text ("Not a number"), `null` when it is empty or a number. */
  errors: [string | null, string | null, string | null];
  /** The legs a press sends; `null` when there is nothing to send. */
  legs: PositionLeg[] | null;
  /** What each leg is: "up" and "down" for a Z leg, "across" for X and Y. */
  phases: ("up" | "down" | "across")[];
  /** Why Go to is greyed, `null` when a press sends the legs. */
  cause: string | null;
  /** The first axis outside the travel (0 to 2) and the line under the row. */
  outside: [number, string] | null;
}

const NONE: GoView = { available: false, z: false, errors: [null, null, null], legs: null, phases: [], cause: null, outside: null };

export function decodeGoView(json: string): GoView {
  try {
    const view = JSON.parse(json) as GoView | null;
    if (view !== null && typeof view === "object" && view.available === true) return view;
  } catch {
    // Fall through: no row.
  }
  return NONE;
}

/** The three fields' texts of a machine, as typed (the committed text, not the display). */
export type GoTyped = [string, string, string];

export const EMPTY_TYPED: GoTyped = ["", "", ""];

/** A committed text shown with three decimals and the minus as U+2212; text that is no number stays. */
export function shownText(text: string): string {
  const trimmed = text.trim().replace("−", "-");
  if (trimmed === "") return "";
  const value = Number(trimmed);
  return Number.isFinite(value) ? value.toFixed(3).replace("-", "−") : text;
}

/** The leg that runs now: the first one the head has not reached (the last one when all are). */
export function currentLeg(legs: readonly PositionLeg[], at: readonly number[] | null): number {
  if (at === null) return 0;
  const reached = (leg: PositionLeg) =>
    [leg.x, leg.y, leg.z].every((target, i) => target === undefined || Math.abs((at[i] ?? 0) - target) < 0.05);
  const index = legs.findIndex((leg) => !reached(leg));
  return index === -1 ? legs.length - 1 : index;
}

/** The footer's segment while the path runs: "Going to position · Z up" (UX notes section 6). */
export function goingLine(phases: readonly string[], legs: readonly PositionLeg[], at: readonly number[] | null): string {
  const phase = phases[currentLeg(legs, at)];
  return phase === "up" ? "Going to position · Z up" : phase === "down" ? "Going to position · Z down" : "Going to position";
}

// The typed values stay for the session, per machine; a reload drops them.
const kept = new Map<string, GoTyped>();

export function keptTyped(profileId: string): GoTyped {
  return kept.get(profileId) ?? EMPTY_TYPED;
}

export function keepTyped(profileId: string, typed: GoTyped): void {
  kept.set(profileId, typed);
}

/** Which fields hold text the session refused ("5o"): they are never sent, whatever else is typed. */
export type GoRefused = [boolean, boolean, boolean];

export const NONE_REFUSED: GoRefused = [false, false, false];

/** The refusal of one field set or cleared; the other fields keep theirs. */
export function withRefused(refused: GoRefused, axis: number, on: boolean): GoRefused {
  const next = [...refused] as GoRefused;
  next[axis] = on;
  return next;
}

/** The greyed cause a refused field gives the button: the text of the field's own refusal. */
export function refusedCause(refused: GoRefused): string | null {
  return refused.some(Boolean) ? "Not a number" : null;
}

/** Enter in a field presses Go to only where the button itself would act (the Jog tab's cause). */
export function enterPresses(why: string | null): boolean {
  return why === null;
}

/** The text of the row's tooltip for a greyed button: the name, then the cause (a `withCause` line). */
export const GO_NAME = "Go to position";
