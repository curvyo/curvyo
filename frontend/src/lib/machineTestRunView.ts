/**
 * The Set up tab's step 5, Test runs (`specs/3q0n-machine-setup-and-jog` slice 4b, UX notes
 * section 8): the session's view of the run as the panel reads it, the actions the session asks
 * the app to do, and the words of the failure and the footer. Pure, so it is tested without a
 * window; every rule (levels, the Return check, Stop and restore) is the session's.
 */
import type { SettingRow } from "./machineSettingsView.ts";

export interface RunControl {
  enabled: boolean;
  cause: string | null;
  busy: boolean;
}

export interface RunLine {
  id: string;
  text: string;
  checked: boolean;
}

export interface RunRung {
  level: number;
  speed: string;
  accel: string;
  returned: string;
  current: boolean;
}

export interface RunLevel {
  n: number;
  of: number;
  rate: string;
  accel: string;
  measure: string;
}

export interface RunDirections {
  x: boolean | null;
  y: boolean | null;
  row: SettingRow | null;
  cause: string | null;
  show: string | null;
}

export interface TestRunView {
  available: true;
  /** Nothing was read yet: the step offers nothing. */
  unread?: boolean;
  mill: boolean;
  z: boolean;
  size: string;
  size_error: string | null;
  size_note: string | null;
  lines: RunLine[];
  phase: "setup" | "writing" | "moving" | "answering" | "ended";
  level: RunLevel | null;
  ladder: RunRung[];
  run: RunControl;
  answering: boolean;
  returned: "yes" | "no" | "not_sure" | null;
  faster: RunControl;
  keep_label: string;
  keep: boolean;
  slower: boolean;
  again: boolean;
  at_cap: boolean;
  show_in_settings: boolean;
  restore: RunControl;
  dont_know: boolean;
  stop: boolean;
  failure: string | null;
  summary: string | null;
  directions: RunDirections;
}

/** What the session asks the app to do, in order. */
export type RunAction =
  | { do: "write"; rows: unknown[] }
  | { do: "move" }
  | { do: "cancel" }
  | { do: "read" }
  | { do: "end"; ending: string };

/** The session's JSON as a view; `null` for anything else or for "not available" (a member). */
export function decodeTestRun(text: string): TestRunView | null {
  try {
    const parsed = JSON.parse(text) as TestRunView | null;
    return parsed !== null && typeof parsed === "object" && parsed.available === true ? parsed : null;
  } catch {
    return null;
  }
}

/** The actions of an event's or a sync's answer; none for `{}` or anything else. */
export function decodeActions(text: string | undefined): RunAction[] {
  try {
    const parsed = JSON.parse(text ?? "{}") as { actions?: RunAction[] };
    return Array.isArray(parsed.actions) ? parsed.actions : [];
  } catch {
    return [];
  }
}

/** The legs of the pattern, or why there are none. */
export function decodeLegs(text: string | undefined): { legs: unknown[] } | { error: string } {
  try {
    const parsed = JSON.parse(text ?? "null") as { legs?: unknown[]; error?: string } | null;
    if (parsed?.legs) return { legs: parsed.legs };
    return { error: parsed?.error ?? "Not available" };
  } catch {
    return { error: "Not available" };
  }
}

/** "Step 5 of 5", or "Step 5 of 5 · Running level 2" while a level runs (UX 8.6). */
export function runFooter(base: string, view: TestRunView | null): string {
  if (view === null || (view.phase !== "writing" && view.phase !== "moving") || view.level === null) return base;
  return `${base} · Running level ${view.level.n}`;
}

/** The Done summary of the step (UX 8.1): "Kept level 3 · 3,750 mm/min", "Not tested". */
export function runSummary(view: TestRunView | null): string | null {
  return view?.summary ?? null;
}

/** The sentence under Faster when it is greyed because nothing higher exists (S4b-C1). */
export const CAP_WORDS = "That is the highest the assistant goes";

/** The answer's name the session takes for the Return check buttons. */
export const RETURN_ANSWERS = [
  { id: "yes", label: "Yes" },
  { id: "no", label: "No" },
  { id: "not_sure", label: "Not sure" },
] as const;
