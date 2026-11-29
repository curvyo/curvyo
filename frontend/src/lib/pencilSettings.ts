// The Pencil bar's values for the app run (`specs/0158-pen-display` slice 1, UX notes §2, §4):
// kept across New and Open, back to the defaults at the next start, never in the document. The
// session reads them at the next stroke; the frontend also remembers whether a pen was seen and
// whether its last stroke lacked pressure (the dimming and the "No pen pressure" state).

/** A pressure curve as the session names it. */
export type PressureCurveName = "soft" | "linear" | "firm";

/** A brush as the session names it (slice 4 criterion 1). */
export type BrushName = "round" | "calligraphy" | "marker";

/** A draw-time width profile as the session names it (slice 4 criterion 23). */
export type DrawProfileName = "pressure" | "uniform" | "taper-start" | "taper-end" | "taper-both";

export interface PencilSettingsState {
  /** Smoothing in percent, 0 to 100 (the Freehand slider's scale: percent / 100 = mm). */
  smoothing: number;
  simulate: boolean;
  /** Min and Max in mm. */
  min: number;
  max: number;
  curve: PressureCurveName;
  /** The Stabiliser's rope in screen px, 0 to 100 (slice 3 criterion 1; 0 off). */
  stabiliser: number;
  /** "Edit selected path" (slice 3 criterion 13; on, Frage 470 A). */
  editSelected: boolean;
  /** Erase: Segment instead of Object (slice 3 criterion 25; Object). */
  eraseSegment: boolean;
  /** The brush (slice 4 criterion 1; Round). */
  brush: BrushName;
  /** The Calligraphy nib angle in degrees, 0 to 179 (45). */
  nibAngle: number;
  /** Blob (slice 4 criterion 15; off, kept while Round hides it). */
  blob: boolean;
  /** Where a Round stroke's widths come from (slice 4 criterion 23; Pressure). */
  profile: DrawProfileName;
  /** Shape mode, the main window's switch (slice 5 criterion 15; off). */
  shapeMode: boolean;
  /** The Hold time in seconds, 0 to 2 in tenths (slice 5 criterion 15; 0.5, 0 off). */
  hold: number;
  /** A pen was seen in this run. */
  penSeen: boolean;
  /** The last pen stroke had no pressure. */
  noPressure: boolean;
}

export const PENCIL_DEFAULTS: PencilSettingsState = {
  smoothing: 40,
  simulate: false,
  min: 0.2,
  max: 2,
  curve: "linear",
  stabiliser: 0,
  editSelected: true,
  eraseSegment: false,
  brush: "round",
  nibAngle: 45,
  blob: false,
  profile: "pressure",
  shapeMode: false,
  hold: 0.5,
  penSeen: false,
  noPressure: false,
};

/** The ranges of Min and Max in mm (criterion 4). */
export const MIN_RANGE: readonly [number, number] = [0.05, 20];
export const MAX_RANGE: readonly [number, number] = [0.1, 50];

const clamp = (value: number, [low, high]: readonly [number, number]) =>
  Number.isNaN(value) ? low : Math.min(high, Math.max(low, value));

/** A new Min: clamped, and a Max below it raised to it, so the value just set is kept. */
export function withMin(state: PencilSettingsState, mm: number): PencilSettingsState {
  const min = clamp(mm, MIN_RANGE);
  return { ...state, min, max: Math.max(state.max, min) };
}

/** A new Max: clamped, and never below Min (raised to it). */
export function withMax(state: PencilSettingsState, mm: number): PencilSettingsState {
  return { ...state, max: Math.max(clamp(mm, MAX_RANGE), state.min) };
}

/** Curve, Min and Max are dimmed while the next stroke cannot use them: Simulate pressure off and
 * no pen seen, or the last pen stroke without pressure. */
export function widthsDimmed(state: PencilSettingsState): boolean {
  return !state.simulate && (!state.penSeen || state.noPressure);
}

/** The state after a finished stroke: `pen` when it came from a pen, `hadPressure` the session's
 * answer (1 yes, 0 no, -1 none yet). */
export function afterStroke(state: PencilSettingsState, pen: boolean, hadPressure: number): PencilSettingsState {
  if (!pen || hadPressure < 0) return state;
  return { ...state, penSeen: true, noPressure: hadPressure === 0 };
}

let state: PencilSettingsState = PENCIL_DEFAULTS;
const listeners = new Set<() => void>();

export function pencilSettings(): PencilSettingsState {
  return state;
}

export function setPencilSettings(next: PencilSettingsState): void {
  if (next !== state) {
    state = next;
    listeners.forEach((listener) => listener());
  }
}

export function subscribePencilSettings(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The session calls the bar's values reach it by. */
export interface PencilSettingsSink {
  set_pencil_smoothing(mm: number): boolean;
  set_pencil_simulate(on: boolean): void;
  set_pencil_min_mm(mm: number): void;
  set_pencil_max_mm(mm: number): void;
  set_pencil_curve(name: string): boolean;
}

/** Hands the values to a session (a new one after New or Open gets them at its first stroke). */
export function applyPencilSettings(session: PencilSettingsSink, values: PencilSettingsState = state): void {
  session.set_pencil_smoothing(values.smoothing / 100);
  session.set_pencil_simulate(values.simulate);
  session.set_pencil_min_mm(values.min);
  session.set_pencil_max_mm(values.max);
  session.set_pencil_curve(values.curve);
}

/** The session calls of slice 3's settings (`specs/0158-pen-display` slice 3 criteria 1, 13, 25). */
export interface StrokeQualitySink {
  set_pencil_stabiliser(px: number): boolean;
  set_pencil_edit_selected(on: boolean): void;
  set_pencil_erase_segment(segment: boolean): void;
}

/** Hands the Stabiliser, Edit selected path and Erase to a session (per window, for the app run). */
export function applyStrokeQuality(session: StrokeQualitySink, values: PencilSettingsState = state): void {
  session.set_pencil_stabiliser(values.stabiliser);
  session.set_pencil_edit_selected(values.editSelected);
  session.set_pencil_erase_segment(values.eraseSegment);
}

/** The session calls of slice 4's settings (`specs/0158-pen-display` slice 4 criteria 1, 15, 23). */
export interface BrushSink {
  set_pencil_brush(code: string): boolean;
  set_pencil_nib_angle(degrees: number): boolean;
  set_pencil_blob(on: boolean): void;
  set_pencil_profile(code: string): boolean;
}

/** Hands the Brush, Nib angle, Blob and Profile to a session (per window, for the app run). */
export function applyBrushSettings(session: BrushSink, values: PencilSettingsState = state): void {
  session.set_pencil_brush(values.brush);
  session.set_pencil_nib_angle(values.nibAngle);
  session.set_pencil_blob(values.blob);
  session.set_pencil_profile(values.profile);
}

/** The session calls of slice 5's settings (`specs/0158-pen-display` slice 5 criterion 15). */
export interface ShapeSink {
  set_pencil_shape(on: boolean): void;
  set_pencil_hold(seconds: number): boolean;
}

/** Hands Shape mode and Hold to a session (per window, for the app run). */
export function applyShapeSettings(session: ShapeSink, values: PencilSettingsState = state): void {
  session.set_pencil_shape(values.shapeMode);
  session.set_pencil_hold(values.hold);
}
