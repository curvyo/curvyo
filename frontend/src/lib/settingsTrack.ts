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
  /** The bar grows from a zero mark both ways (`0161` 29.1, N60: a Pocket's Offset). */
  signed?: boolean;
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
  // `specs/0160` criterion 95: a fabric's densities.
  fill_density_mm: { min: 0.1, max: 2, step: 0.01, decimals: 2 },
  satin_density_mm: { min: 0.2, max: 2, step: 0.01, decimals: 2 },
  angle_deg: whole(0, 179),
  row_spacing_mm: { min: 0.1, max: 2, step: 0.01, decimals: 2 },
  max_stitch_mm: { min: 1, max: 10, step: 0.1, decimals: 1 },
  zigzag_spacing_mm: { min: 0.2, max: 2, step: 0.01, decimals: 2 },
  // `0160` 21.3, 21.4: the fills' Staggers and the shared fill block.
  staggers: whole(1, 20),
  expand_mm: { min: -2, max: 2, step: 0.01, decimals: 2 },
  end_row_spacing_mm: { min: 0.1, max: 2, step: 0.01, decimals: 2 },
  underlay_angle_deg: whole(0, 179),
  underlay_spacing_mm: { min: 0.3, max: 5, step: 0.01, decimals: 2 },
  underlay_inset_mm: { min: -1, max: 5, step: 0.01, decimals: 2 },
  underlay_max_stitch_mm: { min: 1, max: 10, step: 0.1, decimals: 1 },
  // `0160` 21.4: Meander's Scale and Seed, a Gradient's From and To.
  scale_pct: whole(10, 400),
  seed: whole(0, 9999),
  from_pct: whole(0, 100),
  to_pct: whole(0, 100),
  // `0160` 18.4: Bean's Repeats and the Zigzag stitch's Width and Spacing.
  repeats: whole(1, 3),
  width_mm: { min: 0.3, max: 10, step: 0.1, decimals: 1 },
  spacing_mm: { min: 0.4, max: 10, step: 0.1, decimals: 1 },
  depth_mm: { min: 0.1, max: 10, step: 0.1, decimals: 1 },
  // `0161` 18.6: Step-over to 90 %, the Peck bar to the operation's Depth.
  step_over_pct: whole(10, 90),
  peck_mm: { min: 0, max: 10, step: 0.1, decimals: 1 },
  // `0161` 19.4: the Tabs block (Height's bar to the Depth) and a V-carve's Max depth (to the Z
  // travel).
  tab_count: whole(0, 20),
  tab_width_mm: { min: 1, max: 50, step: 0.1, decimals: 1 },
  tab_height_mm: { min: 0.1, max: 10, step: 0.1, decimals: 1 },
  max_depth_mm: { min: 0.1, max: 10, step: 0.1, decimals: 1 },
  // `0161` 28.1, 29.1: a Pocket's Offset (signed, Up and Down pass through 0), Engagement,
  // Spacing and Leave.
  offset_mm: { min: -50, max: 50, step: 0.1, decimals: 1, signed: true },
  engagement_percent: whole(5, 50),
  spacing_percent: whole(50, 100),
  leave_mm: { min: 0, max: 1, step: 0.05, decimals: 2 },
  // `bn46` 3.3: the Ramp angle of Face, Bore and Dogbone slot (a Face's Angle is the embroidery one).
  ramp_angle_deg: { min: 1, max: 20, step: 0.5, decimals: 1 },
  // The plotter's path options (`0159` 19.4): two decimals, the bar to the range's upper end.
  cut_length_mm: { min: 0.2, max: 50, step: 0.01, dragStep: 0.1, decimals: 2 },
  gap_length_mm: { min: 0.2, max: 50, step: 0.01, dragStep: 0.1, decimals: 2 },
  blade_offset_mm: { min: 0, max: 2, step: 0.01, decimals: 2 },
  overcut_mm: { min: 0, max: 5, step: 0.01, decimals: 2 },
  // `0159` criteria 104, 108: Through pressure and the Weeding numbers.
  through_pressure_pct: whole(1, 100),
  weeding_margin_mm: { min: 0, max: 50, step: 0.01, dragStep: 0.5, decimals: 2 },
  weeding_spacing_mm: { min: 5, max: 200, step: 0.01, dragStep: 1, decimals: 2 },
  weeding_gap_mm: { min: 0.5, max: 10, step: 0.01, dragStep: 0.1, decimals: 2 },
  // (Proposal) The bar ends at 5,000 mm/min; up to 50,000 is typed.
  feed_mm_min: { ...whole(1, 5000, 10), typedMax: 50_000 },
  // `specs/hhhm-cnc-materials` UX 8: the spindle's bar runs to the machine's maximum, a typed speed to 100,000.
  rpm: { min: 0, max: 24_000, step: 100, dragStep: 100, decimals: 0, typedMax: 100_000 },
  safe_range_pct: { min: 0, max: 100, step: 5, dragStep: 5, decimals: 0 },
  plunge_mm_min: { ...whole(1, 5000, 10), typedMax: 50_000 },
};

/** `0160` 19.4: the E-stitch's and the Ripple's numbers whose stored keys other kinds share with
 * other ranges. */
const FAMILY_OF_KIND: Readonly<Record<string, Readonly<Record<string, SettingsTrack>>>> = {
  // `specs/0160` criterion 95: a fabric's Pull compensation is 0 to 2 mm.
  fabric: {
    pull_comp_mm: { min: 0, max: 2, step: 0.01, decimals: 2 },
  },
  // `bn46` 3.3: a Chamfer's Width, its bar ending at the bit's limit.
  chamfer: {
    // Two decimals: a bit's limit such as 6.35 mm is shown and typed as it is.
    width_mm: { min: 0.1, max: 6, step: 0.1, decimals: 2 },
  },
  e_stitch: {
    spacing_mm: { min: 0.5, max: 20, step: 0.1, decimals: 1 },
    width_mm: { min: 0.5, max: 10, step: 0.1, decimals: 1 },
  },
  ripple: {
    lines: whole(2, 50),
    spacing_mm: { min: 0.3, max: 20, step: 0.1, decimals: 1 },
  },
  // `0160` 26.4, 26.6 and 26.7: the pattern kinds' numbers.
  pattern_stitch: {
    repeat_length_mm: { min: 1, max: 50, step: 0.1, decimals: 1 },
    width_pct: whole(10, 400),
  },
  cross_stitch: {
    cell_mm: { min: 1, max: 10, step: 0.1, decimals: 1 },
    angle_deg: whole(0, 89),
    coverage_pct: whole(1, 100),
    repeats: whole(1, 3),
  },
  tartan: {
    row_spacing_mm: { min: 0.2, max: 5, step: 0.1, decimals: 1 },
    stitch_length_mm: { min: 1, max: 10, step: 0.1, decimals: 1 },
  },
  // `0160` 20.5: the Satin column's numbers and its underlays'.
  satin_column: {
    pull_comp_mm: { min: -0.5, max: 2, step: 0.01, decimals: 2 },
    max_width_mm: { min: 1, max: 12, step: 0.1, decimals: 1 },
    short_inset_pct: whole(0, 50),
    short_distance_mm: { min: 0, max: 2, step: 0.01, decimals: 2 },
    centre_walk_stitch_mm: { min: 1, max: 10, step: 0.1, decimals: 1 },
    centre_walk_repeats: whole(1, 9),
    contour_stitch_mm: { min: 1, max: 10, step: 0.1, decimals: 1 },
    contour_inset_mm: { min: -1, max: 5, step: 0.01, decimals: 2 },
    zigzag_underlay_spacing_mm: { min: 0.5, max: 10, step: 0.01, decimals: 2 },
    zigzag_underlay_inset_mm: { min: -1, max: 5, step: 0.01, decimals: 2 },
  },
};

/** `0160` 26.5 and 26.7: a fill pattern's Spacing and a sett stripe's Width (`sett.width.<i>`). */
function patternTrack(key: string): SettingsTrack | undefined {
  if (key.startsWith("fill_pattern.spacing_")) return { min: 2, max: 200, step: 0.1, decimals: 1 };
  if (key.startsWith("sett.width.")) return { min: 0.5, max: 100, step: 0.1, decimals: 1 };
  return undefined;
}

/** The bar of family field `key` of an operation of `kind`; `limits` carries the machine's Max
 * speed and Z travel and a Drill's Depth (the end of its Peck bar). */
export function familyTrack(
  key: string,
  limits: { maxSpeed?: unknown; maxDepth?: unknown; depth_mm?: unknown; spindleMax?: unknown; widthMax?: unknown },
  kind = "",
): SettingsTrack {
  const base = FAMILY_OF_KIND[kind]?.[key] ?? FAMILY[key] ?? patternTrack(key) ?? whole(0, 100);
  const ends: Record<string, unknown> = {
    speed: limits.maxSpeed,
    rpm: limits.spindleMax,
    depth_mm: limits.maxDepth,
    max_depth_mm: limits.maxDepth,
    peck_mm: limits.depth_mm,
    tab_height_mm: limits.depth_mm,
    width_mm: limits.widthMax,
  };
  const limit = ends[key];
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
/** Where the zero mark of a signed track sits on the bar (`0161` 29.1, N60), else `null`. */
export function trackZero(track: SettingsTrack): number | null {
  return track.signed === true && track.min < 0 && track.max > 0 ? -track.min / (track.max - track.min) : null;
}

export function trackBar(track: SettingsTrack, value: number | null): number {
  if (value === null || track.max <= track.min) return 0;
  return Math.min(1, Math.max(0, (value - track.min) / (track.max - track.min)));
}

/** A value as the field shows and sends it: no trailing zeros. */
export function trackText(track: SettingsTrack, value: number): string {
  return String(Number(value.toFixed(track.decimals)));
}

/** A value as the field displays it: [`trackText`] with a true minus "\u2212" on a signed bar, as line 3
 * writes it (`0161` 29.1). What is sent keeps the hyphen; the session reads a typed hyphen or true minus alike. */
export function trackShown(track: SettingsTrack, value: number): string {
  const text = trackText(track, value);
  return track.signed === true ? text.replace("-", "\u2212") : text;
}
