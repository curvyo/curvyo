/**
 * The Jog tab's Probe section (`specs/3q0n-machine-setup-and-jog` slice 16, UX notes section 18):
 * what the options come to as a session request, how the session's replies are read, the words of
 * the press and the cause that greys it. Pure, so it is tested without a window. The rules (the
 * legs, the two touches, the geometry, the keep-out check, the proposal) are Rust's.
 */

import type { CorrectionResult } from "@/lib/correctionView";

export type CycleName = "edge" | "corner" | "centre" | "z";
export type Toward = "x+" | "x-" | "y+" | "y-";
export type CornerName = "fl" | "fr" | "bl" | "br";

/** The options as the section holds and remembers them (text where the maker types). */
export interface ProbeOptions {
  cycle: CycleName;
  toward: Toward;
  corner: CornerName;
  /** Hole or boss (a boss is not built: the session refuses it with its words). */
  inside: boolean;
  diameter: string;
  plate: boolean;
  tip: string;
  maxTravel: string;
  tolerance: string;
}

export const DEFAULT_OPTIONS: ProbeOptions = {
  cycle: "edge",
  toward: "x+",
  corner: "fl",
  inside: true,
  diameter: "",
  plate: true,
  tip: "",
  maxTravel: "",
  tolerance: "",
};

export const CORNER_NAMES: Record<CornerName, string> = {
  fl: "Front left corner",
  fr: "Front right corner",
  bl: "Back left corner",
  br: "Back right corner",
};

/** The profile's probe numbers (0161 criteria 75 to 77), `null` without a Probe section. */
export interface ProbeDefaults {
  available: boolean;
  feed: number;
  plate: number;
}

export interface ProbeLegRow {
  label: string;
  detail: string;
  state: "waiting" | "current" | "done" | "failed";
}

export interface ProbeFailure {
  line1: string;
  line2: string;
  line3: string;
  leg: number;
}

export interface ProbeOffer {
  zeros: { axis: string; at: number }[];
  diameter: number | null;
  repeatability: number;
}

export interface ProbeContact {
  axis: string;
  first: number | null;
  second: number;
}

export interface ProbeView {
  started: boolean;
  legs: ProbeLegRow[];
  contacts: ProbeContact[];
  offer: ProbeOffer | null;
  failure: ProbeFailure | null;
  refusal: string | null;
  running: boolean;
  /** The two runs differ by this many mm with nothing changed: no value is offered (UX 14.7). */
  lost: number | null;
  /** An offset was applied: the press reads Check again (UX 14.6). */
  check_again: boolean;
}

/** What one press or answer asks the host to do. */
export interface ProbeStep {
  send?: { type: "Probe"; axis: string; direction: string; max_travel: number; feed: number };
  move?: { to: [number, number, number] };
  failure?: ProbeFailure;
  refusal?: string;
  view?: ProbeView;
}

export interface ProbeProposal {
  /** The proposal was older than ten minutes and is gone (safety rule b). */
  expired?: boolean;
  /** The correction step's result for the axis (the core's rows and words). */
  result?: CorrectionResult;
  set_point?: { type: string; key: string; how: { do: "active_values"; x?: number; y?: number; z?: number } };
}

function parse<T>(text: string | undefined): T | null {
  try {
    return text === undefined ? null : (JSON.parse(text) as T | null);
  } catch {
    return null;
  }
}

export const decodeDefaults = (text: string | undefined): ProbeDefaults | null => {
  const d = parse<ProbeDefaults>(text);
  return d !== null && d.available ? d : null;
};
export const decodeView = (text: string | undefined): ProbeView | null => {
  const v = parse<ProbeView>(text);
  return v !== null && v.started ? v : null;
};
export const decodeStep = (text: string | undefined): ProbeStep => parse<ProbeStep>(text) ?? {};
export const decodeProposal = (text: string | undefined): ProbeProposal => parse<ProbeProposal>(text) ?? {};

const signOf = (c: string) => (c === "+" ? "plus" : "minus");

/** The session's cycle request, `null` while the typed numbers are not numbers (nothing starts). */
export function cycleRequest(o: ProbeOptions): Record<string, unknown> | null {
  if (o.cycle === "edge") return { kind: "edge", axis: o.toward[0], sign: signOf(o.toward[1]) };
  if (o.cycle === "z") return { kind: "z", on: o.plate ? "plate" : "stock_top" };
  if (o.cycle === "corner") {
    const x = o.corner === "fl" || o.corner === "bl" ? "plus" : "minus";
    const y = o.corner === "fl" || o.corner === "fr" ? "plus" : "minus";
    return { kind: "corner", x, y };
  }
  const diameter = number(o.diameter);
  return diameter === null ? null : { kind: "centre", diameter, inside: o.inside };
}

/** A typed number, `null` when empty or not one. */
export function number(text: string): number | null {
  const t = text.trim().replace(",", ".");
  if (t === "") return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : null;
}

/** The request JSON of a start or a plan: options, the profile's numbers, the head, the offset. */
export function requestJson(
  o: ProbeOptions,
  defaults: ProbeDefaults,
  head: [number, number, number],
  workOffset: [number, number, number] | null,
  state: string | null,
): string | null {
  const cycle = cycleRequest(o);
  if (cycle === null) return null;
  const tip = number(o.tip);
  return JSON.stringify({
    cycle,
    tip_diameter: tip,
    max_travel: number(o.maxTravel),
    tolerance: number(o.tolerance),
    feed: defaults.feed,
    plate: defaults.plate,
    head,
    work_offset: workOffset,
    state,
  });
}

/** The label of the press: one leg is Probe, several are Run leg n; Run again after the end. */
export function pressLabel(view: ProbeView | null, options: ProbeOptions): string {
  if (view === null) return options.cycle === "centre" || options.cycle === "corner" ? "Run leg 1" : options.cycle === "z" ? "Run leg 1" : "Probe";
  if (view.check_again) return "Check again";
  if (view.offer !== null || view.failure !== null || view.lost !== null) return "Run again";
  const at = view.legs.findIndex((l) => l.state === "current");
  return view.legs.length === 1 ? "Probe" : `Run leg ${at + 1}`;
}

/** The first cause that greys the press, `null` when it may start (UX 18.5). */
export function pressCause(args: {
  linkCause: string | null;
  state: string | null;
  homeFirst: boolean;
  tipTyped: boolean;
  needsTip: boolean;
  confirmed: boolean;
  running: boolean;
}): string | null {
  if (args.linkCause !== null) return args.linkCause;
  if (args.running) return "Probing";
  if (args.state === "Running" || args.state === "Paused") return "A job is running";
  if (args.state === "Alarm") return "The machine is in Alarm";
  if (args.state === "Jogging") return "Jogging";
  if (args.state !== null && args.state !== "Idle" && args.state !== "Ready" && args.state !== "Done") return "Not idle";
  if (args.homeFirst) return "Home first";
  if (args.needsTip && !args.tipTyped) return "Type the tip diameter";
  if (!args.confirmed) return "Not everything confirmed";
  return null;
}

/** Whether every checklist line is ticked; `checks` may hold more boxes than there are lines. */
export function checklistConfirmed(lines: string[], checks: boolean[]): boolean {
  return lines.every((_, i) => checks[i] === true);
}

/** The checklist lines of the cycle (UX 18.4). */
export function checklist(o: ProbeOptions, fixturesUnchecked: boolean): string[] {
  const lines = ["The spindle is off."];
  lines.push(o.cycle === "z" && o.plate ? "The plate is in place and the clip is on the tool." : "The touch probe is in the spindle and connected.");
  if (fixturesUnchecked) lines.push("Fixtures not checked");
  return lines;
}

/** How a leg's answer from the host reads as an event of the session. */
export function eventOf(answer: { kind: string; at?: number[]; text?: string; cause?: string; code?: string; message?: string }): Record<string, unknown> {
  if (answer.kind === "contact") return { kind: "contact", at: answer.at };
  if (answer.kind === "error" && answer.code === "ProbeClosed") return { kind: "ended", cause: "closed" };
  if (answer.kind === "ended") {
    const text = answer.text ?? "";
    if (answer.cause === "lost") return { kind: "ended", cause: "lost" };
    if (/^Stopped/.test(text)) return { kind: "ended", cause: "stopped" };
    if (/Door/.test(text)) return { kind: "ended", cause: "door" };
    if (/^Controller state|reset|Alarm\.?$/.test(text)) return { kind: "ended", cause: "alarm", text };
    return { kind: "ended", cause: "no_contact", text };
  }
  return { kind: "ended", cause: "alarm", text: answer.message ?? "The connector refused" };
}

/** "−257.400" with a true minus. */
export function mmText(v: number): string {
  const t = v.toFixed(3);
  return t.startsWith("-") ? `−${t.slice(1)}` : t;
}
