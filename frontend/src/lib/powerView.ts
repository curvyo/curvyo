/**
 * The Set up tab's Power step (`specs/3q0n-machine-setup-and-jog` slice 12, UX 16): the session's
 * view as the panel reads it, its actions, the footer words and the chart's geometry. Pure; every
 * rule (the gates, the order of the steps, the linearity, the proposal) is the session's.
 */
import type { CorrectionResult } from "./correctionView.ts";

export type PowerStepId = "power";
export const POWER_TITLE = "Power";

export interface PowerCheck {
  text: string;
  on: boolean;
}

export interface PowerStepRow {
  n: number;
  percent: number;
  s: number;
  reading: string;
  error: string | null;
  fired: boolean;
  current: boolean;
  watts: number | null;
}

/** The ramp block of the step (UX 16.3): the newest ramp's line, its squares for the two picks and
 * Place a ramp's gate. */
export interface PowerRamp {
  line: string;
  /** The powers of the ramp's squares in percent; empty without a ramp. */
  squares: number[];
  place: { enabled: boolean; cause: string | null };
  floor: number | null;
  saturation: number | null;
  /** "Marks from 12 % · no darker from 70 %" with the head's watts; `null` while no pick is stored. */
  picks: string | null;
}

export interface PowerView {
  available: true;
  ramp: PowerRamp;
  supported: boolean;
  checks: PowerCheck[];
  duration: { text: string; error: string | null };
  steps: PowerStepRow[];
  fire: { enabled: boolean; cause: string | null; label: string | null };
  firing: boolean;
  unconfirmed: boolean;
  words: string | null;
  started: boolean;
  linearity: { percent: number; at: number; text: string } | null;
  result: CorrectionResult;
  /** The second reading's field while the core asks for one (UX 14.5). */
  again: { text: string; error: string | null } | null;
  /** The scale was used: the full-power press reads Check again (UX 14.6). */
  check_again: boolean;
  floor: number | null;
  saturation: number | null;
  summary: string;
}

/** What the session asks the app to do. */
export type PowerAction = { do: "fire"; s: number; dwell_ms: number; step: number } | { do: "stop" };

/** What the host answers a fire press with. */
export type FireAnswer =
  | { kind: "ended"; outcome: unknown }
  | { kind: "unsupported" }
  | { kind: "error"; message: string };

/** The session's JSON as a view; `null` for anything else or for "not available" (a member). */
export function decodePower(text: string | undefined): PowerView | null {
  try {
    const parsed = JSON.parse(text ?? "null") as PowerView | null;
    return parsed !== null && typeof parsed === "object" && parsed.available === true && parsed.ramp !== undefined ? parsed : null;
  } catch {
    return null;
  }
}

/** The actions of an event's answer; none for `{}` or anything else. */
export function decodePowerActions(text: string | undefined): PowerAction[] {
  try {
    const parsed = JSON.parse(text ?? "{}") as { actions?: PowerAction[] };
    return Array.isArray(parsed.actions) ? parsed.actions : [];
  } catch {
    return [];
  }
}

/** "Step 7 of 8", with " · Firing step 3" while a step fires and " · Laser state not confirmed" after (UX 16.5, 16.6). */
export function powerFooter(base: string, view: PowerView | null): string {
  if (view === null) return base;
  const firing = view.steps.find((s) => s.current);
  let text = base;
  if (view.firing && firing !== undefined) text += ` · Firing step ${firing.n}`;
  if (view.unconfirmed) text += " · Laser state not confirmed";
  return text;
}

export interface CurvePoint {
  x: number;
  y: number;
  /** The step is the point of the largest deviation. */
  ringed: boolean;
}

export interface CurveGeometry {
  /** The polyline segments: a gap breaks the line. */
  segments: CurvePoint[][];
  /** The straight line through the first and the last reading, `null` with fewer than two. */
  line: [number, number, number, number] | null;
  /** The top of the y axis in watts, rounded up to 5 W. */
  top: number;
}

/** The chart's points in a `width` x `height` box with `pad` around it (UX 16.7); x is S in % (0 to 100). */
export function curveGeometry(
  steps: PowerStepRow[],
  worstAt: number | null,
  width: number,
  height: number,
  pad: number,
): CurveGeometry {
  const readings = steps.filter((s) => s.watts !== null);
  const highest = Math.max(0, ...readings.map((s) => s.watts ?? 0));
  const top = Math.max(5, Math.ceil(highest / 5) * 5);
  const at = (s: PowerStepRow): CurvePoint => ({
    x: pad + ((width - 2 * pad) * s.percent) / 100,
    y: height - pad - ((height - 2 * pad) * (s.watts ?? 0)) / top,
    ringed: worstAt !== null && s.percent === worstAt,
  });
  const segments: CurvePoint[][] = [];
  let run: CurvePoint[] = [];
  for (const s of steps) {
    if (s.watts === null) {
      if (run.length > 0) segments.push(run);
      run = [];
    } else run.push(at(s));
  }
  if (run.length > 0) segments.push(run);
  const first = readings[0];
  const last = readings[readings.length - 1];
  const line =
    first !== undefined && last !== undefined && readings.length >= 2 ? ([at(first).x, at(first).y, at(last).x, at(last).y] as [number, number, number, number]) : null;
  return { segments, line, top };
}

/** The chart's accessible name (UX 16.7). */
export function curveName(view: PowerView): string {
  const n = view.steps.filter((s) => s.watts !== null).length;
  const lin = view.linearity;
  return `Power curve, ${n} readings${lin !== null ? `, linearity error ${lin.percent.toFixed(1)} percent at ${lin.at} percent` : ""}`;
}
