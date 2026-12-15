/**
 * The Set up tab's Calibrate step (`specs/3q0n-machine-setup-and-jog` slice 11, UX 15): the
 * session's view as the panel reads it, its actions and the footer words. Pure; every rule (the
 * legs, the proposal, the discards) is the session's.
 */
import type { CorrectionControl, CorrectionResult } from "./correctionView.ts";

export type CalibrateStepId = "calibrate";
export const CALIBRATE_TITLE = "Calibrate";

export interface CalibrateField {
  text: string;
  error: string | null;
}

export interface CalibrateLine {
  id: string;
  text: string;
  checked: boolean;
}

export interface CalibrateLeg {
  label: string;
  detail: string;
  press: string;
  name: string;
  glyph: "up" | "move";
  control: CorrectionControl;
}

export interface CalibrateView {
  available: true;
  mill: boolean;
  axes: string[];
  axis: string;
  commanded: CalibrateField;
  travel_line: string | null;
  power: CalibrateField;
  speed: CalibrateField;
  lines: CalibrateLine[];
  legs: CalibrateLeg[];
  mark: CorrectionControl;
  mark_name: string;
  measured: CalibrateField;
  /** "Read the settings first" while the key was never read. */
  measured_cause: string | null;
  again: CalibrateField | null;
  result: CorrectionResult;
  phase: "setup" | "marking" | "writing";
  failure: string | null;
  summary: string;
  stop: boolean;
  check_again: boolean;
  cause: string | null;
}

/** What the session asks the app to do, in order. */
export type CalibrateAction =
  | { do: "move" }
  | { do: "job"; name: string; text: string; dialect: string; mode: string }
  | { do: "cancel" }
  | { do: "write"; rows: unknown[]; reason: "calibration" | { calibration_measured: { measured_um: number } } };

/** The session's JSON as a view; `null` for anything else or for "not available" (a member). */
export function decodeCalibrate(text: string | undefined): CalibrateView | null {
  try {
    const parsed = JSON.parse(text ?? "null") as CalibrateView | null;
    return parsed !== null && typeof parsed === "object" && parsed.available === true ? parsed : null;
  } catch {
    return null;
  }
}

/** The actions of an event's or a sync's answer; none for `{}` or anything else. */
export function decodeCalibrateActions(text: string | undefined): CalibrateAction[] {
  try {
    const parsed = JSON.parse(text ?? "{}") as { actions?: CalibrateAction[] };
    return Array.isArray(parsed.actions) ? parsed.actions : [];
  } catch {
    return [];
  }
}

/** "Step 6 of 8", or "Step 6 of 8 · Marking X" while the head moves (UX 15.4). */
export function calibrateFooter(base: string, view: CalibrateView | null): string {
  return view !== null && view.phase === "marking" ? `${base} · Marking ${view.axis}` : base;
}
