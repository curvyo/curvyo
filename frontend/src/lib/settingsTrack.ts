/**
 * The bar scale of an operation settings number (customer 2026-11-29, Frage 438 A): where its
 * Value field's bar starts and ends, the step a drag snaps to, and the step of Up and Down. The
 * session still holds the ranges a typed number must meet and answers with its message; this only
 * draws and moves the bar. Pure functions.
 */

import type { GridName } from "@/hooks/useStylePanel";

/** A settings number's bar. */
export interface SettingsTrack {
  /** The value at the bar's left end. */
  min: number;
  /** The value at the bar's right end. */
  max: number;
  /** Up and Down step by this (Shift: ten times), a fine drag snaps to it. */
  step: number;
  /** A plain drag snaps to this (a coarse drag to ten times it); `step` unless given. */
  dragStep?: number;
  /** The decimals the field shows and sends. */
  decimals: number;
  /** The largest value Up reaches when the bar ends below what may be typed (Feed, Plunge). */
  typedMax?: number;
}

const whole = (min: number, max: number, dragStep?: number): SettingsTrack => ({ min, max, step: 1, dragStep, decimals: 0 });

/** Power is typed to 0.1 %, its bar and steps go by whole percent. */
const POWER: SettingsTrack = { min: 1, max: 100, step: 1, decimals: 1 };

/** The laser's Power, Speed (to the machine's max feed) and Passes. */
export const laserTrack = (field: "power" | "speed" | "passes", maxSpeed: number): SettingsTrack =>
  field === "power" ? POWER : field === "speed" ? whole(1, maxSpeed, 10) : whole(1, 20);

/** The ranges of the session's messages for the family numbers ("Stitch length is 1.0 to 10.0 mm."). */
const FAMILY: Readonly<Record<string, SettingsTrack>> = {
  pressure: whole(1, 100),
  passes: whole(1, 10),
  speed: whole(1, 800),
  stitch_length_mm: { min: 1, max: 10, step: 0.1, decimals: 1 },
  angle_deg: whole(0, 179),
  row_spacing_mm: { min: 0.1, max: 2, step: 0.01, decimals: 2 },
  max_stitch_mm: { min: 1, max: 10, step: 0.1, decimals: 1 },
  zigzag_spacing_mm: { min: 0.2, max: 2, step: 0.01, decimals: 2 },
  depth_mm: { min: 0.1, max: 10, step: 0.1, decimals: 1 },
  // (Proposal) The bar ends at 5,000 mm/min; up to 50,000 is typed.
  feed_mm_min: { ...whole(1, 5000, 10), typedMax: 50_000 },
  plunge_mm_min: { ...whole(1, 5000, 10), typedMax: 50_000 },
};

/** The bar of family field `key`; `limits` carries the machine's Max speed and Z travel. */
export function familyTrack(key: string, limits: { maxSpeed?: unknown; maxDepth?: unknown }): SettingsTrack {
  const base = FAMILY[key] ?? whole(0, 100);
  const limit = key === "speed" ? limits.maxSpeed : key === "depth_mm" ? limits.maxDepth : undefined;
  return typeof limit === "number" && Number.isFinite(limit) && limit > base.min ? { ...base, max: limit } : base;
}

const within = (track: SettingsTrack, value: number, max: number) =>
  Number(Math.min(max, Math.max(track.min, value)).toFixed(track.decimals));

/** The value at position `p` (0 to 1) of a drag on `grid`. */
export function trackValueAt(track: SettingsTrack, p: number, grid: GridName): number {
  const base = track.dragStep ?? track.step;
  const unit = grid === "fine" ? track.step : grid === "coarse" ? base * 10 : base;
  const raw = track.min + p * (track.max - track.min);
  return within(track, track.min + Math.round((raw - track.min) / unit) * unit, track.max);
}

/** `steps` steps of Up and Down from `value` (Shift: ten times the step); an off-grid value stays
 * off the grid (60.5 % steps to 61.5 %). Within the bar, or up to `typedMax`. */
export function trackStepped(track: SettingsTrack, value: number, steps: number, grid: GridName): number {
  const unit = grid === "coarse" ? track.step * 10 : track.step;
  const max = Math.max(track.typedMax ?? track.max, value);
  return within(track, value + steps * unit, steps > 0 ? max : Math.max(track.max, value));
}

/** How full the bar of `value` is, 0 to 1. */
export function trackBar(track: SettingsTrack, value: number | null): number {
  if (value === null || track.max <= track.min) return 0;
  return Math.min(1, Math.max(0, (value - track.min) / (track.max - track.min)));
}

/** A value as the field shows and sends it: no trailing zeros. */
export function trackText(track: SettingsTrack, value: number): string {
  return String(Number(value.toFixed(track.decimals)));
}
