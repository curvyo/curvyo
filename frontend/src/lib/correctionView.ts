/**
 * The correction step (`specs/3q0n-machine-setup-and-jog` UX 14): the session's list of proposals as
 * the panel reads it. It decodes the core's JSON and words nothing: the numbers, the percent and the
 * lines are `curvyo-library-core`'s.
 */

export interface CorrectionControl {
  enabled: boolean;
  cause: string | null;
  busy: boolean;
}

export interface CorrectionRow {
  name: string;
  key: string;
  was: string;
  new: string;
  change: string;
  source: string;
  aria: string;
  /** "30.000 mm is far from what was commanded (100.000 mm)." */
  far: string | null;
  /** The lock sentence: the press is replaced by the lock glyph (UX 14.8). */
  locked: string | null;
  press: CorrectionControl;
  press_name: string;
}

export interface CorrectionResult {
  kind: "empty" | "within" | "proposal" | "differ" | "lost";
  measured_line: string | null;
  row: CorrectionRow | null;
  differ_line: string | null;
  /** The polite announcement when a proposal appears (UX 14.10). */
  announce: string | null;
}

/** A press ignores clicks this long after its row appeared (UX 14.3). */
export const CONFIRM_GUARD_MS = 400;

/** The words of a position that was lost between two measurements (UX 14.7). */
export const LOST_LINE = "Position lost? Home and measure again";

/** The line of the result slot for a result without a row (UX 14.4, 14.5, 14.7). */
export function resultLine(result: CorrectionResult): string | null {
  if (result.kind === "within") return "Within tolerance, no change proposed";
  if (result.kind === "differ") return result.differ_line;
  if (result.kind === "lost") return LOST_LINE;
  return null;
}

/** The icon-less word of a press and its unit for a second entry: Write a setting, Use a value of
 * the profile, Apply a work offset (UX 14.3). */
export type PressWord = "Write" | "Use" | "Apply";

/** The unit of the second measurement's field: millimetres for a length, watts for a power. */
export interface AgainUnit {
  suffix: string;
  word: string;
}
export const MILLIMETRES: AgainUnit = { suffix: "mm", word: "millimetres" };
export const WATTS: AgainUnit = { suffix: "W", word: "watts" };
