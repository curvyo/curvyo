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
  kind: "empty" | "within" | "proposal" | "differ";
  measured_line: string | null;
  row: CorrectionRow | null;
  differ_line: string | null;
  /** The polite announcement when a proposal appears (UX 14.10). */
  announce: string | null;
}

/** A press ignores clicks this long after its row appeared (UX 14.3). */
export const CONFIRM_GUARD_MS = 400;

/** The line of the result slot for a result without a row (UX 14.4, 14.5). */
export function resultLine(result: CorrectionResult): string | null {
  if (result.kind === "within") return "Within tolerance, no change proposed";
  if (result.kind === "differ") return result.differ_line;
  return null;
}
