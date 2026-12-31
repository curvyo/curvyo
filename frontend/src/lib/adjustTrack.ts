/**
 * The bar scale of an Adjustments group number (`specs/cb8k-image-sharpen` criterion 29): where
 * its Value field's bar starts and ends, how a drag position maps to a value, and the step of a
 * wheel notch, an arrow key and their Shift step. The session holds the ranges a typed number
 * must meet and answers with its message; this only draws and moves the bar. Pure functions.
 */

import type { GridName } from "@/hooks/useStylePanel";
import type { StepField } from "./adjustmentsView.ts";
import type { ImageFieldName } from "./operationSettingsView.ts";
import { pow10 } from "./powersOfTen.ts";
import { logTrackPosition, logTrackValue } from "./sliderCurve.ts";

/** An Adjustments number's bar. */
export interface AdjustTrack {
  /** The value at the bar's left end. */
  min: number;
  /** The value at the bar's right end. */
  max: number;
  /** One wheel notch or arrow key; a fine drag snaps to it. */
  step: number;
  /** Shift+wheel and Shift+arrow; a coarse drag snaps to it. */
  large: number;
  /** The decimals the field shows and sends. */
  decimals: number;
  /** A logarithmic bar (Proposal P12): the useful values sit in the first percent of a linear one. */
  log?: boolean;
  /** The bar grows from a zero mark both ways (Channel mix). */
  signed?: boolean;
}

/** Strength: whole percent, Shift ten (`0135` criterion 26). */
export const STRENGTH_TRACK: AdjustTrack = { min: 0, max: 100, step: 1, large: 10, decimals: 0 };

/** The step fields whose bar is logarithmic (Proposal P12): the radii, Contours' Line width,
 * Levels' Gamma and Resize's Width. */
const LOG_KEYS = new Set(["radius_um", "width_um", "gamma_centi", "width_px"]);

/** The bar of step field `field` of a row of `kind`, from the range the session gives. */
export function stepFieldTrack(kind: string, field: StepField): AdjustTrack {
  const step = pow10(-field.decimals);
  const log = LOG_KEYS.has(field.key) && field.min > 0 && field.max > field.min && kind !== "crop";
  return {
    min: field.min,
    max: field.max,
    step,
    large: step * 10,
    decimals: field.decimals,
    log,
    signed: field.min < 0 && field.max > 0,
  };
}

/** The picture's dither fields (Proposal P15): the session's ranges ("Threshold is 0 to 100 %.",
 * "Cell size is 0.20 to 5.00 mm.", "Angle is 0 to 89°."), the Image settings' steps. */
const DITHER_TRACKS: Partial<Record<ImageFieldName, AdjustTrack>> = {
  threshold: { min: 0, max: 100, step: 1, large: 10, decimals: 0 },
  screen_size: { min: 0.2, max: 5, step: 0.05, large: 0.5, decimals: 2 },
  screen_angle: { min: 0, max: 89, step: 1, large: 15, decimals: 0 },
};

/** The bar of the picture's dither field `name`; a linear 0 to 100 for a field it does not know. */
export function ditherFieldTrack(name: ImageFieldName): AdjustTrack {
  return DITHER_TRACKS[name] ?? { min: 0, max: 100, step: 1, large: 10, decimals: 0 };
}

const clamp = (track: AdjustTrack, value: number) => Math.min(track.max, Math.max(track.min, value));
const rounded = (track: AdjustTrack, value: number) => Number(value.toFixed(track.decimals));

/** How full the bar of `value` is, 0 to 1. */
export function adjustBar(track: AdjustTrack, value: number): number {
  if (!(track.max > track.min) || !Number.isFinite(value)) return 0;
  const v = clamp(track, value);
  if (track.log) return logTrackPosition(track.min, track.max, v);
  return (v - track.min) / (track.max - track.min);
}

/** Where the zero mark of a signed bar sits, else `null`. */
export function adjustZero(track: AdjustTrack): number | null {
  return track.signed === true ? adjustBar(track, 0) : null;
}

/** The value at position `p` (0 to 1) of a drag on `grid`: snapped to the step (fine), ten steps
 * (coarse) or, on a plain drag, the step; within the range. */
export function adjustValueAt(track: AdjustTrack, p: number, grid: GridName): number {
  const at = Math.min(1, Math.max(0, Number.isFinite(p) ? p : 0));
  const raw = track.log
    ? logTrackValue(track.min, track.max, at)
    : track.min + at * (track.max - track.min);
  const unit = grid === "coarse" ? track.large : track.step;
  return rounded(track, clamp(track, Math.round(raw / unit) * unit));
}

/** `steps` notches or arrow keys from `value` (coarse: the large step), within the range. */
export function adjustStepped(track: AdjustTrack, value: number, steps: number, grid: GridName): number {
  const unit = grid === "coarse" ? track.large : track.step;
  return rounded(track, clamp(track, value + steps * unit));
}

/** A value as the field shows and sends it, at the field's decimals. */
export function adjustText(track: AdjustTrack, value: number): string {
  return value.toFixed(track.decimals);
}
