// The Tool change pane's state and model (`specs/3q0n` slice 9, ADR qyhc decision 5, `ux-notes.md`
// 13): whether it is open and offered, the view the wasm session builds for one change, and the
// live facts the connector's status gives it. The step marks come from the connector's guide
// rows only; a step that has no row of its own is marked by the rows that prove it.
import { type GuideView, type StopRecord } from "./connectorText.ts";
import { claimPane, registerPaneCloser, releasePane } from "./sidePaneStore.ts";

/** One leg of the route, in machine mm. */
export interface LegView {
  number: number;
  label: string;
  from: [number, number] | null;
  to: [number, number];
  controller: boolean;
  row: boolean;
  flags: { fixture: string; text: string }[];
}

/** One step of the list. */
export interface StepView {
  label: string;
  actor: "automatic" | "you" | "controller";
  row: string | null;
  leg: number | null;
}

/** What the wasm session gives for one change (`ToolChangeView`). */
export interface ToolChangeView {
  path: "written" | "controller";
  subject: string;
  area: { min: [number, number]; max: [number, number] };
  stock: { min: [number, number]; max: [number, number] } | null;
  fixtures: { name: string; outline: [number, number][]; label?: string | null }[];
  pockets: { number: number; tool: number; at: [number, number]; ringed: boolean }[];
  sensor: [number, number];
  legs: LegView[];
  steps: StepView[];
  checks: string[];
  raise_to: number | null;
  /** The safe Z the maker raised this change to. */
  raised?: number | null;
}

/** The view of `json`, `null` for `null` or text that does not read. */
export function readToolChangeView(json: string): ToolChangeView | null {
  try {
    const value: unknown = JSON.parse(json);
    if (typeof value !== "object" || value === null) return null;
    const v = value as Partial<ToolChangeView>;
    return Array.isArray(v.legs) && Array.isArray(v.steps) && Array.isArray(v.pockets) ? (value as ToolChangeView) : null;
  } catch {
    return null;
  }
}

/** The guide that belongs to the pane's change: the reference run is another change (the first
 * tool probed before the first cut), so its rows are not this change's facts. */
export function changeGuide(view: GuideView | null): GuideView | null {
  return view !== null && view.reference !== true ? view : null;
}

/** What a step stands at: from its guide row, else from the rows that prove it. */
export type StepState = "waiting" | "done" | "failed" | "controller";

/** The state of each step of `view` under the live guide `live` (`null`: nothing runs). The
 * controller's steps are never done by us (S9-C16). A leg without a row of its own is done when
 * the probe touched, which it cannot do without the head having gone there. */
export function stepStates(view: ToolChangeView, live: GuideView | null): StepState[] {
  const state = (row: string) => live?.rows.find((r) => r.row === row)?.state;
  return view.steps.map((step) => {
    if (step.actor === "controller") return "controller";
    const own = step.row === null ? state("probe_touched") : state(step.row);
    if (own === "failed") return "failed";
    if (own === "done" || own === "confirmed") return "done";
    return "waiting";
  });
}

/** The first step that is not done: the current one; `-1` when all are or nothing runs. */
export function currentStep(states: StepState[], running: boolean): number {
  if (!running) return -1;
  return states.findIndex((s) => s === "waiting" || s === "failed");
}

/** The footer's left text: "Leg 6 of 8 · To the sensor", or "8 legs" with nothing in play. */
export function footerText(view: ToolChangeView, current: number): string {
  const rows = view.legs.filter((l) => l.row);
  const step = view.steps[current];
  const leg = step?.leg == null ? null : view.legs.find((l) => l.number === step.leg);
  if (leg === null || leg === undefined) return step ? step.label : `${rows.length} legs`;
  return `Leg ${leg.number} of ${rows.length} · ${leg.label}`;
}

/** The leg a step stands at: its own, else the nearest one before it; `null` before the first. */
export function legOfStep(view: ToolChangeView, index: number): number | null {
  for (let i = index; i >= 0; i--) {
    const leg = view.steps[i]?.leg;
    if (leg !== null && leg !== undefined) return leg;
  }
  return null;
}

/** The footer's "Stopped at leg 6 · To the sensor" (S9-C19): the step the change stood at. */
export function stoppedText(view: ToolChangeView, stop: StopRecord): string {
  const at = stop.row === null ? -1 : view.steps.findIndex((s) => s.row === stop.row);
  if (at < 0) return "Stopped";
  const leg = legOfStep(view, at);
  const label = view.legs.find((l) => l.number === leg)?.label;
  return leg === null || label === undefined ? `Stopped at ${view.steps[at].label}` : `Stopped at leg ${leg} · ${label}`;
}

const signed = (n: number) => n.toFixed(3).replace("-", "−");

/** The long form with the head's position (UX 13.6): "Stopped at leg 6 · To the sensor, X 288.000 Y 160.000 Z −2.000." */
export function stoppedLine(view: ToolChangeView, stop: StopRecord): string {
  const head = stoppedText(view, stop);
  return stop.mpos === null ? `${head}.` : `${head}, X ${signed(stop.mpos[0])} Y ${signed(stop.mpos[1])} Z ${signed(stop.mpos[2])}.`;
}

/** The step marks while the Play bar plays the change: the steps before `played` are done, the
 * controller's stay "controller" (S9-C16, S9-C17). */
export function playStates(view: ToolChangeView, played: number): StepState[] {
  return view.steps.map((step, i) => (step.actor === "controller" ? "controller" : i < played ? "done" : "waiting"));
}

/** Where the played head is: the end of the leg of the current step, `null` before the first. */
export function playHead(view: ToolChangeView, played: number): [number, number] | null {
  const leg = legOfStep(view, Math.min(played, view.steps.length - 1));
  const to = view.legs.find((l) => l.number === leg)?.to;
  return to ?? null;
}

/** The live facts of the connector, published by the machine controls. */
export interface ToolChangeLive {
  view: GuideView | null;
  /** The reported machine position. */
  position: [number, number, number] | null;
  /** The reported work offset X, Y and Z. */
  offset: [number, number, number] | null;
  /** Where the last change ended, once the guide is gone (S9-C19). */
  stopped: StopRecord | null;
  owner: boolean;
  /** Whether the Operations Stop is enabled. */
  stoppable: boolean;
  idle: boolean;
  stop: () => void;
  confirm: (row: string) => void;
  retry: () => void;
}

let live: ToolChangeLive | null = null;
const liveListeners = new Set<() => void>();

/** The live facts, `null` without a connected machine. */
export function toolChangeLive(): ToolChangeLive | null {
  return live;
}

export function subscribeToolChangeLive(listener: () => void): () => void {
  liveListeners.add(listener);
  return () => liveListeners.delete(listener);
}

const sameTriple = (a: [number, number, number] | null, b: [number, number, number] | null) =>
  a === b || (a !== null && b !== null && a[0] === b[0] && a[1] === b[1] && a[2] === b[2]);

/** Whether two publications carry the same facts and the same presses (`null` equals `null`). */
export function sameToolChangeLive(a: ToolChangeLive | null, b: ToolChangeLive | null): boolean {
  if (a === null || b === null) return a === b;
  return (
    a.view === b.view &&
    sameTriple(a.position, b.position) &&
    sameTriple(a.offset, b.offset) &&
    a.stopped === b.stopped &&
    a.owner === b.owner &&
    a.stoppable === b.stoppable &&
    a.idle === b.idle &&
    a.stop === b.stop &&
    a.confirm === b.confirm &&
    a.retry === b.retry
  );
}

/** The machine controls' publication; one that changes nothing tells no listener (UX review M1:
 * a listener that renders the footer again must not publish it again). */
export function publishToolChangeLive(next: ToolChangeLive | null): void {
  if (sameToolChangeLive(live, next)) return;
  live = next;
  for (const listener of liveListeners) listener();
}

let open = false;
let available = false;
const listeners = new Set<() => void>();

function changed(): void {
  for (const listener of listeners) listener();
}

export function toolChangeOpen(): boolean {
  return open;
}

/** Whether the toggles are in the tree: the page's changer is usable and the job has a change. */
export function toolChangeAvailable(): boolean {
  return available;
}

export function setToolChangeAvailable(next: boolean): void {
  if (available === next) return;
  available = next;
  if (!available) closeToolChange();
  changed();
}

export function subscribeToolChange(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The pane's DOM ids: the toggles name it with `aria-controls`. */
export const TOOL_CHANGE_PANE_ID = "tool-change-pane";
export const TOOL_CHANGE_TOGGLE_ID = "tool-change-toggle";

export function closeToolChange(): void {
  if (!open) return;
  open = false;
  releasePane("tool-change");
  changed();
}

/** The two toggles: opening closes the other side pane (the Machine pane, the 3D preview). */
export function toggleToolChange(): void {
  if (open) {
    closeToolChange();
    return;
  }
  if (!available) return;
  open = true;
  claimPane("tool-change");
  changed();
}

registerPaneCloser("tool-change", closeToolChange);
