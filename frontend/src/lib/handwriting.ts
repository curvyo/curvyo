// The Handwriting mode's values of one window (`specs/0158-pen-display` slice 6 criteria 1, 19;
// UX notes 15.1, 15.2): whether the mode is on and the Pause, session only, never stored. The
// session reads them at every frame and every mode change.

import type { TraceParam } from "./traceText.ts";

export interface HandwritingState {
  /** The main window's Text mode is Handwriting (the pen window keeps its own rail tool). */
  on: boolean;
  /** The Pause in seconds, 0 to 5 in halves (1.5; 0 is Off). */
  pause: number;
}

/** The values at the start of a window. */
export const HANDWRITING_DEFAULTS: HandwritingState = { on: false, pause: 1.5 };

/** Pause, seconds in halves (criterion 1, UX notes 15.2). */
export const PAUSE_PARAM: TraceParam = {
  name: "smooth",
  label: "Pause",
  kind: "tenths",
  unit: "s",
  min: 0,
  max: 5,
  default: HANDWRITING_DEFAULTS.pause,
  step: 0.5,
  big_step: 0.5,
  fine_step: 0.5,
  group: "pencil",
  advanced: false,
  choices: [],
};

export const PAUSE_TOOLTIP = "Pause: convert this long after the pen lifts; Off converts only on Convert";
export const MODE_TOOLTIP = "Handwriting (experimental): write with the pen; after a pause or Convert the writing becomes text";
export const NOTHING_WRITTEN = "Nothing written yet.";
/** The polite announcement of a job that runs past [`READING_ANNOUNCE_MS`] (criterion 8). */
export const READING_ANNOUNCEMENT = "Reading handwriting";
export const READING_ANNOUNCE_MS = 1000;

/** The Pause rounded to a half and clamped to 0 to 5. */
export function clampPause(seconds: number): number {
  if (!Number.isFinite(seconds)) return HANDWRITING_DEFAULTS.pause;
  return Math.round(Math.min(5, Math.max(0, seconds)) * 2) / 2;
}

/** What the Pause field shows: "Off" at 0. */
export function pauseDisplay(seconds: number): string | undefined {
  return seconds === 0 ? "Off" : undefined;
}

let state: HandwritingState = HANDWRITING_DEFAULTS;
const listeners = new Set<() => void>();

/** The window's values. */
export function handwriting(): HandwritingState {
  return state;
}

/** Sets the window's values. */
export function setHandwriting(next: HandwritingState): void {
  state = { on: next.on, pause: clampPause(next.pause) };
  for (const listener of listeners) listener();
}

export function subscribeHandwriting(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}
