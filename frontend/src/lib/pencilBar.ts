// The rules of the brush-first Pencil bar and pen strip (`specs/0158-pen-display` slice 4 criteria
// 1, 15, 23, 30; UX notes 13.1 to 13.3, 13.6): which controls each brush shows, which are dimmed
// and why, the row 2 "Changed" line and the stored row 2 state. No React, so node tests can check
// them.

import type { BarStorage } from "./textBarRows.ts";
import type { TraceParam } from "./traceText.ts";
import {
  type BrushName,
  type DrawProfileName,
  PENCIL_DEFAULTS,
  type PencilSettingsState,
  widthsDimmed,
} from "./pencilSettings.ts";
import { WIDTH_PRESETS, WIDTH_PRESET_GLYPHS } from "./widthPresets.ts";

/** The brushes, text items (UX notes 13.2; main bar widths). */
export const BRUSHES: readonly { value: BrushName; label: string; tooltip: string; icon: string; width: number }[] = [
  {
    value: "round",
    label: "Round",
    tooltip: "Round: a line with a width profile; a plotter draws its centre line",
    icon: "Round",
    width: 60,
  },
  {
    value: "calligraphy",
    label: "Calligraphy",
    tooltip: "Calligraphy: a filled shape drawn with a flat nib; a plotter draws its outline",
    icon: "Calligraphy",
    width: 92,
  },
  {
    value: "marker",
    label: "Marker",
    tooltip: "Marker: a filled shape with round ends; a plotter draws its outline",
    icon: "Marker",
    width: 64,
  },
];

/** The pen strip's brush widths (UX notes 13.1). */
export const PEN_BRUSH_WIDTHS: Record<BrushName, number> = { round: 72, calligraphy: 112, marker: 80 };

/** The Pressure glyph: a band with two swells, thick, thin, thick, in the presets' 24 px box. */
export const PRESSURE_GLYPH = "M3 7q9 7 18 0v10q-9-7-18 0z";

/** The draw-time profiles: Pressure, then the Style panel's four (UX notes 13.2). */
export const PROFILES: readonly { value: DrawProfileName; label: string; tooltip: string; glyph: string }[] = [
  { value: "pressure", label: "Pressure", tooltip: "Pressure: the pen's pressure sets the width", glyph: PRESSURE_GLYPH },
  ...WIDTH_PRESETS.map((preset) => ({
    value: preset.code,
    label: preset.label,
    tooltip: preset.tooltip,
    glyph: WIDTH_PRESET_GLYPHS[preset.code],
  })),
];

/** The Nib angle field: whole degrees 0 to 179, arrows 1, Shift 15 (UX notes 13.2). */
export const NIB_ANGLE_PARAM: TraceParam = {
  name: "smooth",
  label: "Angle",
  kind: "integer",
  unit: "°",
  min: 0,
  max: 179,
  default: PENCIL_DEFAULTS.nibAngle,
  step: 1,
  big_step: 15,
  fine_step: 1,
  group: "pencil",
  advanced: false,
  choices: [],
};

export const NIB_ANGLE_TOOLTIP = "Nib angle: 0° is horizontal, counted counter-clockwise";
export const SHAPE_MODE_TOOLTIP =
  "Shape mode: a stroke that looks like a line or a shape becomes one; a scribble over objects deletes them";
export const HOLD_TOOLTIP =
  "Hold: keep the pen still this long at the end of a stroke to turn it into a shape; 0 turns it off";
/** Hold, seconds in tenths (slice 5 criterion 15, UX notes 14.1). */
export const HOLD_PARAM: TraceParam = {
  name: "smooth",
  label: "Hold",
  kind: "tenths",
  unit: "s",
  min: 0,
  max: 2,
  default: PENCIL_DEFAULTS.hold,
  step: 0.1,
  big_step: 0.5,
  fine_step: 0.1,
  group: "pencil",
  advanced: false,
  choices: [],
};
export const BLOB_TOOLTIP = "Blob: a stroke that overlaps shapes of the same fill on this layer merges with them";
export const MAX_TOOLTIP = "Max: the width at full pressure";

/** The reason of a control that needs pen pressure (slice 1). */
export const NEEDS_PRESSURE = "Needs pen pressure or Simulate pressure.";
/** The reason of a control a Uniform or Taper profile makes ineffective (UX notes 13.3). */
export const NEEDS_PRESSURE_PROFILE = "Needs the Pressure profile.";

/** What the current brush shows (UX notes 13.3); hidden controls keep their values. */
export interface ShownControls {
  profile: boolean;
  editSelected: boolean;
  nibAngle: boolean;
  blob: boolean;
}

export function shownControls(state: PencilSettingsState): ShownControls {
  const round = state.brush === "round";
  return { profile: round, editSelected: round, nibAngle: state.brush === "calligraphy", blob: !round };
}

/** The dim reason of each control that the same brush could use after one more change, `null`
 * when it is live (UX notes 13.3; the first matching reason wins). */
export interface DimReasons {
  max: string | null;
  min: string | null;
  curve: string | null;
  simulate: string | null;
}

export function dimReasons(state: PencilSettingsState): DimReasons {
  const noPressure = widthsDimmed(state) ? NEEDS_PRESSURE : null;
  if (state.brush !== "round") {
    // An outline brush's nib is Max without pressure (criterion 4).
    return { max: null, min: noPressure, curve: noPressure, simulate: null };
  }
  if (state.profile !== "pressure") {
    return { max: null, min: NEEDS_PRESSURE_PROFILE, curve: NEEDS_PRESSURE_PROFILE, simulate: NEEDS_PRESSURE_PROFILE };
  }
  return { max: noPressure, min: noPressure, curve: noPressure, simulate: null };
}

/** The "Changed: ..." line of the closed expander: the row 2 controls away from their defaults, in
 * row 2's order; `null` when none is. `withErase` for the main window, whose row 2 holds Erase. */
export function changedRow2(state: PencilSettingsState, withErase: boolean): string | null {
  const names: string[] = [];
  if (state.smoothing !== PENCIL_DEFAULTS.smoothing) names.push("Smoothing");
  if (state.stabiliser !== PENCIL_DEFAULTS.stabiliser) names.push("Stabiliser");
  if (state.simulate !== PENCIL_DEFAULTS.simulate) names.push("Simulate pressure");
  if (state.min !== PENCIL_DEFAULTS.min) names.push("Min");
  if (state.curve !== PENCIL_DEFAULTS.curve) names.push("Curve");
  if (withErase && state.eraseSegment !== PENCIL_DEFAULTS.eraseSegment) names.push("Erase");
  return names.length > 0 ? `Changed: ${names.join(", ")}` : null;
}

/** The main window's row 2 state, a per-user preference (UX notes 13.1, "Bar overflow"). */
export const PENCIL_BAR_ROW2_KEY = "curvyo.pencil-bar-row2";

function defaultStorage(): BarStorage | undefined {
  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
}

/** Whether the main bar's row 2 was open when last toggled; anything unreadable is closed. */
export function readPencilRow2(storage: BarStorage | undefined = defaultStorage()): boolean {
  try {
    return storage?.getItem(PENCIL_BAR_ROW2_KEY) === "true";
  } catch {
    return false;
  }
}

/** Remembers the main bar's row 2 state; a failing write is ignored. */
export function writePencilRow2(open: boolean, storage: BarStorage | undefined = defaultStorage()): void {
  try {
    storage?.setItem(PENCIL_BAR_ROW2_KEY, JSON.stringify(open));
  } catch {
    /* Not kept; the next start shows row 2 closed. */
  }
}
