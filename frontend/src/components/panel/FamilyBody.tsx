import { useLayoutEffect, useRef, useState } from "react";
import { Activity, Anchor, ArrowDownToLine, Dices, Equal, FlipHorizontal2, Grid3x3, Layers, Minus, Plus, RotateCcw, RotateCw, Route, Rows3, Shapes, Square, SquareDashed, X } from "lucide-react";

import { RowTrash } from "@/components/panel/FontTreeRows";
import { MaterialPick } from "@/components/panel/MaterialPick";
import { TabsGlyph } from "@/components/panel/OperationGlyphs";
import { OutputPick } from "@/components/panel/OutputPick";
import { flatFields } from "@/components/panel/FlatBody";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { SettingsValueField } from "@/components/panel/SettingsNumberFields";
import { type ColourConverters, ThreadPick } from "@/components/panel/ThreadPick";
import { ToolPick } from "@/components/panel/ToolPick";
import { CncInfoButton } from "@/components/panel/CncInfo";
import { operationOrigin } from "@/lib/cncInfoRequest";
import { CncReasonLines, CncResultLines, CncStepDown } from "@/components/panel/CncOperationNumbers";
import { Button } from "@/components/ui/button";
import { ToggleButton } from "@/components/ui/toggle-button";
import { GLYPH, SMALL_ICON_PX } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import type { FamilyBody, OperationRow } from "@/lib/operationsView";
import { familyTrack } from "@/lib/settingsTrack";

interface FamilyBodyProps {
  row: OperationRow;
  body: FamilyBody;
  /** Types `text` into the row's field `field`: the field message, empty when it took. */
  onEdit: (field: string, text: string) => string;
  onReturnToRow: () => void;
  /** The list's window item key of the row, for its measured height. */
  rowKey: string;
  /** Reports the body's height, as the laser body does, so the window item fits it. */
  onHeight: (key: string, height: number) => void;
  /** The thread pick's colour converters; absent (a render without the session), every colour reads as black. */
  hsv?: ColourConverters;
}

/** One number field of a family row: the laser's settings Value field (UX unify 8, customer
 * 2026-11-29, Frage 438 A). */
export interface NumberField {
  key: string;
  label: string;
  /** The word inside the field, when the label is too long for its width. */
  prefix?: string;
  unit: string;
  /** The unit spelled out for `aria-valuetext`. */
  unitWords: string;
  width: 112 | 196 | 228;
  /** The id of the line under the field that explains it (`aria-describedby`). */
  describedBy?: string;
}

const PRESSURE: NumberField = { key: "pressure", label: "Pressure", unit: "%", unitWords: "percent", width: 112 };
const PASSES: NumberField = { key: "passes", label: "Passes", unit: "×", unitWords: "passes", width: 112 };
const SPEED: NumberField = { key: "speed", label: "Speed", unit: "mm/s", unitWords: "millimetres per second", width: 228 };
const MM = "millimetres";

// The plotter's path options (`0159` 19.4).
const CUT_LENGTH: NumberField = { key: "cut_length_mm", label: "Cut length", prefix: "Cut", unit: "mm", unitWords: MM, width: 112 };
const GAP_LENGTH: NumberField = { key: "gap_length_mm", label: "Gap length", prefix: "Gap", unit: "mm", unitWords: MM, width: 112 };
const BLADE_OFFSET: NumberField = { key: "blade_offset_mm", label: "Blade offset", prefix: "Offset", unit: "mm", unitWords: MM, width: 112 };
const BLADE_OFFSET_ALONE: NumberField = { key: "blade_offset_mm", label: "Blade offset", unit: "mm", unitWords: MM, width: 228 };
const OVERCUT: NumberField = { key: "overcut_mm", label: "Overcut", unit: "mm", unitWords: MM, width: 112 };
// `0159` UX 26.1: Cut through's pressure and the Weeding group's numbers.
const THROUGH_PRESSURE: NumberField = { key: "through_pressure_pct", label: "Through pressure", unit: "%", unitWords: "percent", width: 228 };
const WEED_MARGIN: NumberField = { key: "weeding_margin_mm", label: "Margin", unit: "mm", unitWords: MM, width: 228 };
const WEED_SPACING: NumberField = { key: "weeding_spacing_mm", label: "Spacing", unit: "mm", unitWords: MM, width: 112 };
const WEED_GAP: NumberField = { key: "weeding_gap_mm", label: "Gap", unit: "mm", unitWords: MM, width: 112 };

/** The plotter row's number lines, top to bottom (`0159` 19.4): on a Design Space page only what
 * the file carries, Perforate's two lengths. */
function plotterLines(kind: string, setsNumbers: boolean, pressure = true): NumberField[][] {
  if (setsNumbers) return kind === "perforate" ? [[CUT_LENGTH, GAP_LENGTH]] : [];
  // `0159` 24.2 (C39): a CutcutGo row has no Pressure; its line keeps the other fields.
  if (!pressure) {
    return plotterLines(kind, false)
      .map((line) => line.filter((f) => f !== PRESSURE))
      .filter((line) => line.length > 0);
  }
  switch (kind) {
    case "cut":
      return [[PRESSURE, PASSES], [SPEED], [BLADE_OFFSET, OVERCUT]];
    case "perforate":
      return [[CUT_LENGTH, GAP_LENGTH], [PRESSURE, PASSES], [SPEED], [BLADE_OFFSET_ALONE]];
    case "score":
      return [[PRESSURE, PASSES], [SPEED]];
    default:
      return [[PRESSURE], [SPEED]];
  }
}

/** A plotter row's Choice strip as the session sends it (`0159` 19.4, 20.4): Score's Tool, Cut's
 * Blade or Foil's Size, only the cells the machine has on. */
interface PlotterStrip {
  field: string;
  label: string;
  value: string;
  cells: { id: string; label: string }[];
  breakAfter: string[];
}

function plotterStrip(value: unknown): PlotterStrip | null {
  if (typeof value !== "object" || value === null) return null;
  const strip = value as Partial<PlotterStrip>;
  if (typeof strip.field !== "string" || !Array.isArray(strip.cells)) return null;
  return {
    field: strip.field,
    label: typeof strip.label === "string" ? strip.label : "",
    value: typeof strip.value === "string" ? strip.value : "",
    cells: strip.cells,
    breakAfter: Array.isArray(strip.breakAfter) ? strip.breakAfter : [],
  };
}

const EMBROIDERY: Record<string, NumberField[][]> = {
  running: [[{ key: "stitch_length_mm", label: "Stitch length", unit: "mm", unitWords: MM, width: 228 }]],
  tatami: [
    [
      { key: "angle_deg", label: "Angle", unit: "°", unitWords: "degrees", width: 112 },
      { key: "row_spacing_mm", label: "Row spacing", prefix: "Rows", unit: "mm", unitWords: MM, width: 112 },
    ],
    [
      { key: "max_stitch_mm", label: "Max stitch", prefix: "Max", unit: "mm", unitWords: MM, width: 112 },
      { key: "staggers", label: "Staggers", unit: "", unitWords: "rows", width: 112 },
    ],
  ],
  // `0160` 21.4: Contour's Row spacing and Stitch length.
  contour: [
    [
      { key: "row_spacing_mm", label: "Row spacing", prefix: "Rows", unit: "mm", unitWords: MM, width: 112 },
      { key: "stitch_length_mm", label: "Stitch length", prefix: "Length", unit: "mm", unitWords: MM, width: 112 },
    ],
  ],
  satin: [[{ key: "zigzag_spacing_mm", label: "Zigzag spacing", unit: "mm", unitWords: MM, width: 228 }]],
  // `0160` 21.4: Guided, Meander, Circular and Gradient.
  guided: [
    [
      { key: "row_spacing_mm", label: "Row spacing", prefix: "Rows", unit: "mm", unitWords: MM, width: 112 },
      { key: "max_stitch_mm", label: "Max stitch", prefix: "Max", unit: "mm", unitWords: MM, width: 112 },
    ],
    [{ key: "staggers", label: "Staggers", unit: "", unitWords: "rows", width: 112 }],
  ],
  meander: [
    [
      { key: "scale_pct", label: "Scale", unit: "%", unitWords: "percent", width: 112 },
      { key: "angle_deg", label: "Angle", unit: "°", unitWords: "degrees", width: 112 },
    ],
    [{ key: "stitch_length_mm", label: "Stitch length", prefix: "Length", unit: "mm", unitWords: MM, width: 112 }],
  ],
  circular: [
    [
      { key: "row_spacing_mm", label: "Row spacing", prefix: "Rows", unit: "mm", unitWords: MM, width: 112 },
      { key: "stitch_length_mm", label: "Stitch length", prefix: "Length", unit: "mm", unitWords: MM, width: 112 },
    ],
  ],
  gradient: [
    [
      { key: "angle_deg", label: "Angle", unit: "°", unitWords: "degrees", width: 112 },
      { key: "row_spacing_mm", label: "Row spacing", prefix: "Rows", unit: "mm", unitWords: MM, width: 112 },
    ],
    [
      { key: "max_stitch_mm", label: "Max stitch", prefix: "Max", unit: "mm", unitWords: MM, width: 112 },
      { key: "staggers", label: "Staggers", unit: "", unitWords: "rows", width: 112 },
    ],
    [
      { key: "from_pct", label: "From", unit: "%", unitWords: "percent", width: 112 },
      { key: "to_pct", label: "To", unit: "%", unitWords: "percent", width: 112 },
    ],
  ],
  // `0160` 18.4: Bean's Repeats is a Value field (1 to 3), Manual has none.
  bean: [
    [
      { key: "stitch_length_mm", label: "Stitch length", prefix: "Length", unit: "mm", unitWords: MM, width: 112 },
      { key: "repeats", label: "Repeats", unit: "×", unitWords: "times", width: 112 },
    ],
  ],
  zigzag: [
    [
      { key: "width_mm", label: "Width", unit: "mm", unitWords: MM, width: 112 },
      { key: "spacing_mm", label: "Spacing", unit: "mm", unitWords: MM, width: 112 },
    ],
  ],
  // `0160` 19.4: the E-stitch's Spacing and Width, then its Side strip.
  e_stitch: [
    [
      { key: "spacing_mm", label: "Spacing", unit: "mm", unitWords: MM, width: 112 },
      { key: "width_mm", label: "Width", unit: "mm", unitWords: MM, width: 112 },
    ],
  ],
  // `0160` 26.4, 26.6 and 26.7: Pattern stitch, Cross stitch and Tartan.
  pattern_stitch: [
    [
      { key: "repeat_length_mm", label: "Repeat length", prefix: "Repeat", unit: "mm", unitWords: MM, width: 112 },
      { key: "width_pct", label: "Width", unit: "%", unitWords: "percent", width: 112 },
    ],
    [{ key: "stitch_length_mm", label: "Stitch length", prefix: "Length", unit: "mm", unitWords: MM, width: 112 }],
  ],
  cross_stitch: [
    [
      { key: "cell_mm", label: "Cell", unit: "mm", unitWords: MM, width: 112 },
      { key: "angle_deg", label: "Angle", unit: "°", unitWords: "degrees", width: 112 },
    ],
    [
      { key: "coverage_pct", label: "Coverage", unit: "%", unitWords: "percent", width: 112 },
      { key: "repeats", label: "Repeats", unit: "×", unitWords: "times", width: 112 },
    ],
  ],
  tartan: [
    [
      { key: "angle_deg", label: "Angle", unit: "°", unitWords: "degrees", width: 112 },
      { key: "row_spacing_mm", label: "Row spacing", prefix: "Rows", unit: "mm", unitWords: MM, width: 112 },
    ],
    [{ key: "stitch_length_mm", label: "Stitch length", prefix: "Length", unit: "mm", unitWords: MM, width: 112 }],
  ],
  // `0160` 19.4: the Ripple's Lines and Spacing, its Direction strip, then Stitch length.
  ripple: [
    [
      { key: "lines", label: "Lines", unit: "", unitWords: "lines", width: 112 },
      { key: "spacing_mm", label: "Spacing", unit: "mm", unitWords: MM, width: 112 },
    ],
  ],
};

/** `0160` 19.4: the E-stitch's Side and the Ripple's Direction. */
const STITCH_SIDES = ["Inside", "Outside"].map((label) => ({ id: label.toLowerCase(), label, tooltip: label, content: label }));
const RIPPLE_DIRECTIONS = ["Inward", "Outward"].map((label) => ({ id: label.toLowerCase(), label, tooltip: label, content: label }));
const RIPPLE_LENGTH: NumberField = { key: "stitch_length_mm", label: "Stitch length", unit: "mm", unitWords: MM, width: 228 };

// `0160` 20.5: the Satin column's numbers, its Short stitches pair and the three underlays, each
// with the two fields that unfold under its switch.
const SATIN_SPACING: NumberField = { key: "zigzag_spacing_mm", label: "Zigzag spacing", unit: "mm", unitWords: MM, width: 228 };
const PULL: NumberField = { key: "pull_comp_mm", label: "Pull compensation", unit: "mm", unitWords: MM, width: 228 };
// `0160` 27.1: a letter's column is sewn at most this wide.
const MAX_WIDTH: NumberField = { key: "max_width_mm", label: "Max width", unit: "mm", unitWords: MM, width: 112 };
const SHORT_INSET: NumberField = { key: "short_inset_pct", label: "Inset", unit: "%", unitWords: "percent", width: 112 };
const SHORT_DISTANCE: NumberField = { key: "short_distance_mm", label: "Distance", unit: "mm", unitWords: MM, width: 112 };
const UNDERLAYS: { key: string; label: string; icon: typeof SquareDashed; fields: [NumberField, NumberField] }[] = [
  {
    key: "centre_walk",
    label: "Centre walk",
    icon: Minus,
    fields: [
      { key: "centre_walk_stitch_mm", label: "Stitch length", prefix: "Length", unit: "mm", unitWords: MM, width: 112 },
      { key: "centre_walk_repeats", label: "Repeats", unit: "×", unitWords: "times", width: 112 },
    ],
  },
  {
    key: "contour",
    label: "Contour",
    icon: Equal,
    fields: [
      { key: "contour_stitch_mm", label: "Stitch length", prefix: "Length", unit: "mm", unitWords: MM, width: 112 },
      { key: "contour_inset_mm", label: "Inset", unit: "mm", unitWords: MM, width: 112 },
    ],
  },
  {
    key: "zigzag_underlay",
    label: "Zigzag",
    icon: Activity,
    fields: [
      { key: "zigzag_underlay_spacing_mm", label: "Spacing", unit: "mm", unitWords: MM, width: 112 },
      { key: "zigzag_underlay_inset_mm", label: "Inset", unit: "mm", unitWords: MM, width: 112 },
    ],
  },
];
// `0160` 21.3: the fill block of every fill (Expand, End row spacing, Underlay) and 21.4 Contour's
// strips.
const EXPAND: NumberField = { key: "expand_mm", label: "Expand", unit: "mm", unitWords: MM, width: 112 };
const END_ROWS: NumberField = { key: "end_row_spacing_mm", label: "End row spacing", unit: "mm", unitWords: MM, width: 228 };
const FILL_UNDERLAY: NumberField[][] = [
  [
    { key: "underlay_angle_deg", label: "Angle", unit: "°", unitWords: "degrees", width: 112 },
    { key: "underlay_spacing_mm", label: "Row spacing", prefix: "Rows", unit: "mm", unitWords: MM, width: 112 },
  ],
  [
    { key: "underlay_inset_mm", label: "Inset", unit: "mm", unitWords: MM, width: 112 },
    { key: "underlay_max_stitch_mm", label: "Max stitch", prefix: "Max", unit: "mm", unitWords: MM, width: 112 },
  ],
];
const strip = (labels: [string, string][]) => labels.map(([id, label]) => ({ id, label, tooltip: label, content: label }));
const CONTOUR_STRATEGIES = strip([
  ["inner_to_outer", "Inner to outer"],
  ["single_spiral", "Single spiral"],
  ["double_spiral", "Double spiral"],
]);
const JOINS = strip([
  ["round", "Round"],
  ["miter", "Mitered"],
]);
const GUIDED_STRATEGIES = strip([
  ["copy", "Copy"],
  ["parallel_offset", "Parallel offset"],
]);
const SEED: NumberField = { key: "seed", label: "Seed", unit: "", unitWords: "", width: 112 };
const SEED_BUTTON =
  "flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";

/** One Meander tile as the session sends it (`0160` 21.5): its lines `[x1, y1, x2, y2]` in the 16 px grid. */
interface TileOption {
  id: string;
  name: string;
  lines: [number, number, number, number][];
}

/** A Meander body's tiles as the session sends them (`0160` 21.5). */
export function tilesOf(value: unknown): TileOption[] {
  if (!Array.isArray(value)) return [];
  const isLine = (l: unknown): l is [number, number, number, number] =>
    Array.isArray(l) && l.length === 4 && l.every((n) => typeof n === "number" && Number.isFinite(n));
  return value
    .filter((t): t is { id: string; name?: unknown; lines?: unknown } => typeof t === "object" && t !== null && typeof (t as { id?: unknown }).id === "string")
    .map((t) => ({
      id: t.id,
      name: typeof t.name === "string" ? t.name : t.id,
      lines: Array.isArray(t.lines) ? t.lines.filter(isLine) : [],
    }));
}

/** A tile's 16 px preview (`0160` 21.5): its own lines from the session, 1 px ink, never scaled. */
function TilePreview({ lines }: { lines: TileOption["lines"] }) {
  return (
    <svg width={16} height={16} viewBox="0 0 16 16" aria-hidden className="shrink-0 text-[var(--toolbar-icon)]">
      {lines.map(([x1, y1, x2, y2], at) => (
        <line key={at} x1={x1} y1={y1} x2={x2} y2={y2} stroke="currentColor" strokeWidth={1} vectorEffect="non-scaling-stroke" strokeLinecap="round" />
      ))}
    </svg>
  );
}

/** The item part of a Circular row's selected items (`0160` 21.7), `null` without one. */
function itemCentreOf(value: unknown): { own: boolean } | null {
  if (typeof value !== "object" || value === null) return null;
  return { own: (value as { own?: unknown }).own === true };
}

/** `0160` 26.6: Cross stitch's Method strip. */
const CROSS_METHODS = [
  { id: "full", label: "Full X", tooltip: "Full X", content: "Full X" },
  { id: "half", label: "Half (/)", tooltip: "Half (/)", content: "Half" },
  { id: "upright", label: "Upright (+)", tooltip: "Upright (+)", content: "Upright" },
];
/** `0160` 26.5: the fill pattern's Mode strip. */
const PATTERN_MODES = strip([
  ["add", "Add"],
  ["shift", "Shift"],
]);
/** `0160` criterion 149: the six fills with a Fill pattern group. */
const FILL_PATTERN_KINDS = new Set(["tatami", "contour", "guided", "meander", "circular", "gradient"]);
const SPACING_X: NumberField = { key: "fill_pattern.spacing_x_mm", label: "Spacing X", prefix: "X", unit: "mm", unitWords: MM, width: 112 };
const SPACING_Y: NumberField = { key: "fill_pattern.spacing_y_mm", label: "Spacing Y", prefix: "Y", unit: "mm", unitWords: MM, width: 112 };

/** A row's motif as the session sends it (`0160` 26.3): its name, `null` without one. */
function motifOf(value: unknown): { name: string } | null {
  if (typeof value !== "object" || value === null) return null;
  const name = (value as { name?: unknown }).name;
  return typeof name === "string" ? { name } : null;
}

/** A Tartan's sett as the session sends it (`0160` 26.7). */
function settOf(value: unknown): { colour: string; widthMm: number }[] {
  if (!Array.isArray(value)) return [];
  return value
    .filter((s): s is { colour: string; widthMm: number } => typeof s === "object" && s !== null && typeof s.colour === "string" && typeof s.widthMm === "number")
    .map((s) => ({ colour: s.colour, widthMm: s.widthMm }));
}

/** The fills with an End row spacing (`0160` 21.3). */
const END_ROW_KINDS = new Set(["tatami", "circular"]);
/** The fills without Expand (`0160` criterion 82). */
const NO_EXPAND = new Set(["guided"]);

/** `0160` 20.5: a group heading, the "Work areas" heading look. */
const HEADING = "text-[11px] font-semibold text-[var(--panel-muted-fg)]";

const PER_MIN = "millimetres per minute";
const DEPTH: NumberField = { key: "depth_mm", label: "Depth", unit: "mm", unitWords: MM, width: 112 };
const FEED: NumberField = { key: "feed_mm_min", label: "Feed", unit: "mm/min", unitWords: PER_MIN, width: 228 };
const PLUNGE: NumberField = { key: "plunge_mm_min", label: "Plunge", unit: "mm/min", unitWords: PER_MIN, width: 228 };
// `specs/hhhm-cnc-materials` UX 8: the typed Spindle speed and the operation's own Safe range (its (i) beside it).
const SPINDLE: NumberField = { key: "rpm", label: "Spindle speed", unit: "rpm", unitWords: "revolutions per minute", width: 228 };
const SAFE_RANGE: NumberField = { key: "safe_range_pct", label: "Safe range", unit: "%", unitWords: "percent", width: 196 };
// `0161` 18.6: a Pocket's Step-over, a Drill's Peck beside its Depth.
const STEP_OVER: NumberField = { key: "step_over_pct", label: "Step-over", unit: "%", unitWords: "percent", width: 228 };
const PECK: NumberField = { key: "peck_mm", label: "Peck", unit: "mm", unitWords: MM, width: 112 };
// `0161` 28.1, 29.1: a Pocket's Offset, the Clearing's own numbers and Leave.
const OFFSET: NumberField = { key: "offset_mm", label: "Offset", unit: "mm", unitWords: MM, width: 228 };
const ENGAGEMENT: NumberField = { key: "engagement_percent", label: "Engagement", unit: "%", unitWords: "percent", width: 228 };
const SPACING: NumberField = { key: "spacing_percent", label: "Spacing", unit: "%", unitWords: "percent", width: 112 };
const LEAVE: NumberField = { key: "leave_mm", label: "Leave", unit: "mm", unitWords: MM, width: 228 };
const CLEARINGS = [
  { id: "rings", label: "Rings", tooltip: "Rings", content: "Rings" },
  { id: "adaptive", label: "Adaptive", tooltip: "Adaptive", content: "Adaptive" },
  { id: "plunge", label: "Plunge", tooltip: "Plunge", content: "Plunge" },
];
const PATTERNS = [
  { id: "grid", label: "Grid", tooltip: "Grid", content: "Grid" },
  { id: "staggered", label: "Staggered", tooltip: "Staggered", content: "Staggered" },
];
// `0161` 19.4: a V-carve's Max depth, a Profile's Tabs block (Count and Width, then Height).
const MAX_DEPTH: NumberField = { key: "max_depth_mm", label: "Max depth", unit: "mm", unitWords: MM, width: 228 };
const TAB_COUNT: NumberField = { key: "tab_count", label: "Count", unit: "", unitWords: "", width: 112 };
const TAB_WIDTH: NumberField = { key: "tab_width_mm", label: "Width", unit: "mm", unitWords: MM, width: 112 };
const TAB_HEIGHT: NumberField = { key: "tab_height_mm", label: "Height", unit: "mm", unitWords: MM, width: 228 };
const HAIRLINE_LOOK = "my-1 h-px bg-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)]";
const SIDES = [
  { id: "outside", label: "Outside", tooltip: "Outside", content: "Outside" },
  { id: "inside", label: "Inside", tooltip: "Inside", content: "Inside" },
  { id: "on_line", label: "On the line", tooltip: "On the line", content: "On the line" },
];

/** `specs/bn46` kinds whose fields `FlatBody` draws. */
const FLAT_KINDS = new Set(["face", "bore", "chamfer", "dogbone"]);

const ROW = "flex items-center gap-1";
const MUTED = "text-[11px] text-[var(--panel-muted-fg)]";
/** `0160` 19.4: the Ripple's "Placed: 3 lines", the `0139` Placed look. */
const PLACED = "text-[12px] text-[var(--panel-muted-fg)]";
/** A label and its value on one line (`0160` UX 23.2's Start and End). */
const LABEL_VALUE = "flex h-7 w-[228px] items-center justify-between gap-2 text-xs";

/** The converters before the session exists: every colour reads as black. */
const NO_COLOUR: ColourConverters = { hsvOf: () => [-1, 0, 0], rgbOf: () => 0 };

/** A plotter row's material part (`0159` UX 21.2) as the session sends it. */
interface PlotterMaterialPart {
  value: string;
  currentId: string | null;
  entries: { id: string; name: string; thicknessMm: number; kinds: []; disabled: string | null }[];
  set: Record<string, number> | null;
  overrides: string[];
}

function plotterMaterialOf(value: unknown): PlotterMaterialPart | null {
  if (typeof value !== "object" || value === null) return null;
  const part = value as Partial<PlotterMaterialPart>;
  if (typeof part.value !== "string" || !Array.isArray(part.entries)) return null;
  return {
    value: part.value,
    currentId: typeof part.currentId === "string" ? part.currentId : null,
    entries: part.entries,
    set: typeof part.set === "object" && part.set !== null ? part.set : null,
    overrides: Array.isArray(part.overrides) ? part.overrides : [],
  };
}

/** A Depth's count line: a Pocket counts "levels" (`0161` N59), the other kinds "passes". */
function countLine(n: number, levels: boolean): string {
  const [one, many] = levels ? ["level", "levels"] : ["pass", "passes"];
  return `${n} ${n === 1 ? one : many}`;
}

function text(value: unknown): string {
  return value === null || value === undefined ? "" : String(value);
}

function numberOf(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** An embroidery row's fabric part (`0160` 22.4): the fabric's values and the typed keys. */
function fabricPartOf(value: unknown): { values: Record<string, unknown>; typed: string[] } | null {
  if (typeof value !== "object" || value === null) return null;
  const { values, typed } = value as { values?: unknown; typed?: unknown };
  if (typeof values !== "object" || values === null || !Array.isArray(typed)) return null;
  return { values: values as Record<string, unknown>, typed: typed.filter((k): k is string => typeof k === "string") };
}

/**
 * The unfolded body of a plotter, embroidery or CNC row (ADR 0098 decision 3, UX unify 6 and 8;
 * `0159` 7.2, `0160` 5.3, `0161` 6.3): the family's numbers in the laser's Value fields with their bars, its
 * choices as Choice strips, the thread as the colour pick of `0160` 5.3 and the CNC tool as the
 * pick of the page's tools the kind takes (`0161` 6.3, 18.6, 19.4: Profile with its Tabs, Pocket, Drill, V-carve). Every commit is the family's own step; Reset to tool is
 * one step for both feeds.
 */
/** `0160` UX 23.5: an embroidery row's Order block as the session sends it. */
interface Sewing {
  order: string;
  /** `null` where the kind has no travel (lines, Contour, Meander). */
  travel: boolean | null;
  trimAfter: string;
  ties: boolean;
}

function sewingOf(value: unknown): Sewing | null {
  if (typeof value !== "object" || value === null) return null;
  const v = value as Record<string, unknown>;
  return {
    order: text(v.order),
    travel: typeof v.travel === "boolean" ? v.travel : null,
    trimAfter: text(v.trimAfter),
    ties: v.ties === true,
  };
}

/** `0160` UX 23.2: the item part while a selected item runs in the row. */
interface ItemSewing {
  start: string;
  /** `null` where the kind takes no End. */
  end: string | null;
  /** `null` on a fill. */
  direction: string | null;
  anySet: boolean;
}

function itemSewingOf(value: unknown): ItemSewing | null {
  if (typeof value !== "object" || value === null) return null;
  const v = value as Record<string, unknown>;
  return {
    start: text(v.start),
    end: typeof v.end === "string" ? v.end : null,
    direction: typeof v.direction === "string" ? v.direction : null,
    anySet: v.anySet === true,
  };
}

const ORDERS = strip([
  ["nearest", "Nearest"],
  ["drawing", "Drawing order"],
  ["right_to_left", "Right to left"],
  ["left_to_right", "Left to right"],
]);
const TRIMS = strip([
  ["automatic", "Automatic"],
  ["always", "Always"],
  ["never", "Never"],
]);
const DIRECTIONS = strip([
  ["automatic", "Automatic"],
  ["as_drawn", "As drawn"],
  ["reversed", "Reversed"],
]);

export function FamilyBodyView({ row, body, onEdit, onReturnToRow, rowKey, onHeight, hsv = NO_COLOUR }: FamilyBodyProps) {
  const box = useRef<HTMLDivElement>(null);
  const patternButton = useRef<HTMLButtonElement>(null);
  // `0160` UX 26.7, `0081`: the sett stripe whose trash is armed (a second press removes it).
  const [armedStripe, setArmedStripe] = useState<number | null>(null);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return undefined;
    const report = () => onHeight(rowKey, Math.ceil(element.getBoundingClientRect().height));
    report();
    const observer = new ResizeObserver(report);
    observer.observe(element);
    return () => observer.disconnect();
  }, [onHeight, rowKey]);
  // The session's message is the chip, as on a laser row.
  const commit = (f: NumberField) => (typed: string) => onEdit(f.key, typed);
  // `0160` 22.4: a value typed against the page's fabric shows the fabric's under it.
  const fabric = fabricPartOf(body.fields.fabric);
  // `0159` UX 21.2: a number typed against the linked material shows the material's under it.
  const material = body.family === "plotter" ? plotterMaterialOf(body.fields.material) : null;
  const fabricLine = (key: string): string | null => {
    const typed = material?.set?.[key];
    if (material?.overrides.includes(key) && typeof typed === "number") return `Material ${typed}`;
    const value = fabric?.values[key];
    return fabric?.typed.includes(key) && typeof value === "number" ? `Fabric ${value.toFixed(2)}` : null;
  };
  const switchLine = (key: string, on: boolean) => {
    const value = fabric?.values[key];
    return fabric?.typed.includes(key) && typeof value === "boolean" && value !== on ? (
      <p className={MUTED}>{value ? "Fabric: on" : "Fabric: off"}</p>
    ) : null;
  };
  const field = (f: NumberField, values: Record<string, unknown>, sourceLine?: string | null) => (
    <SettingsValueField
      key={f.key}
      label={f.prefix ?? f.label}
      name={f.unit ? `${f.label}, ${f.unit}` : f.label}
      value={numberOf(values[f.key])}
      track={familyTrack(f.key, values, body.kind)}
      unit={f.unit}
      unitWords={f.unitWords}
      width={f.width}
      line={sourceLine ?? fabricLine(f.key)}
      describedBy={f.describedBy}
      onCommit={commit(f)}
      onReturnFocus={onReturnToRow}
    />
  );
  const resetToFabric =
    fabric && fabric.typed.length > 0 ? (
      <Button icon={RotateCcw} className="w-fit" onClick={() => onEdit("reset_to_fabric", "")}>
        Reset to fabric
      </Button>
    ) : null;
  const rows = (lines: NumberField[][], values: Record<string, unknown>) =>
    lines.map((line) => (
      <div key={line.map((f) => f.key).join("-")} className={ROW}>
        {line.map((f) => field(f, values))}
      </div>
    ));
  // `0160` 21.3: the shared fill block at the end of every fill's body.
  const fillBlock = (kind: string, values: Record<string, unknown>) => (
    <>
      {NO_EXPAND.has(kind) ? null : field(EXPAND, values)}
      {END_ROW_KINDS.has(kind) ? (
        <div className="flex flex-col gap-1">
          <ToggleButton
            icon={Rows3}
            label="End row spacing"
            pressed={values.end_row_spacing_mm !== null && values.end_row_spacing_mm !== undefined}
            onPressedChange={(on) => onEdit("end_row_spacing_mm", on ? "true" : "false")}
            onReturnFocus={onReturnToRow}
          />
          {values.end_row_spacing_mm !== null && values.end_row_spacing_mm !== undefined ? field(END_ROWS, values) : null}
        </div>
      ) : null}
      <ToggleButton
        icon={Layers}
        label="Underlay"
        pressed={values.underlay === true}
        onPressedChange={(on) => onEdit("underlay", on ? "true" : "false")}
        onReturnFocus={onReturnToRow}
      />
      {switchLine("underlay", values.underlay === true)}
      {values.underlay === true ? rows(FILL_UNDERLAY, values) : null}
    </>
  );
  // `0160` UX 23.5: Order, Travel (the fills that travel), Trim after and Ties under one heading.
  const orderBlock = (sewing: Sewing | null) =>
    sewing ? (
      <div className="flex flex-col gap-1">
        <div aria-hidden className={HAIRLINE_LOOK} />
        <p className={HEADING}>Order</p>
        <PresetStrip
          label="Order"
          cells={ORDERS}
          value={sewing.order}
          onPress={(id) => onEdit("order", id)}
          onReturnFocus={onReturnToRow}
          width="w-[228px]"
          fixedRows={{ breakAfter: ["drawing"] }}
        />
        {sewing.travel !== null ? (
          <ToggleButton
            icon={Route}
            label="Travel"
            pressed={sewing.travel}
            onPressedChange={(on) => onEdit("travel", on ? "true" : "false")}
            onReturnFocus={onReturnToRow}
          />
        ) : null}
        <p className={HEADING}>Trim after</p>
        <PresetStrip
          label="Trim after"
          cells={TRIMS}
          value={sewing.trimAfter}
          onPress={(id) => onEdit("trim_after", id)}
          onReturnFocus={onReturnToRow}
          width="w-[228px]"
        />
        <ToggleButton
          icon={Anchor}
          label="Ties"
          pressed={sewing.ties}
          onPressedChange={(on) => onEdit("ties", on ? "true" : "false")}
          onReturnFocus={onReturnToRow}
        />
      </div>
    ) : null;
  // `0160` UX 23.2: Start, End and Direction of the selected items, last in the row.
  const itemPart = (item: ItemSewing | null) =>
    item ? (
      <div className="flex flex-col gap-1">
        <div aria-hidden className={HAIRLINE_LOOK} />
        <div className={LABEL_VALUE}>
          <span className="text-[var(--panel-muted-fg)]">Start</span>
          <span className="truncate text-[var(--toolbar-icon)]">{item.start}</span>
        </div>
        {item.anySet ? (
          <Button icon={RotateCcw} aria-label="Automatic start" className="w-fit" onClick={() => onEdit("item_automatic_start", "")}>
            Automatic
          </Button>
        ) : null}
        {item.end !== null ? (
          <div className={LABEL_VALUE}>
            <span className="text-[var(--panel-muted-fg)]">End</span>
            <span className="truncate text-[var(--toolbar-icon)]">{item.end}</span>
          </div>
        ) : null}
        {item.direction !== null ? <p className={HEADING}>Direction</p> : null}
        {item.direction !== null ? (
          <PresetStrip
            label="Direction"
            cells={DIRECTIONS}
            value={item.direction}
            onPress={(id) => onEdit("item_direction", id)}
            onReturnFocus={onReturnToRow}
            width="w-[228px]"
          />
        ) : null}
      </div>
    ) : null;
  // `0160` UX 26.3: the Motif row, its Set motif (hidden while it cannot act, Frage
  // MF-MOTIF-GREY A: the panel hides what cannot act), and Clear motif.
  const motifRow = (field: string) => {
    const motif = motifOf(body.fields.motif);
    const cause = typeof body.fields.motifCause === "string" ? body.fields.motifCause : null;
    return (
      <div className={`${ROW} h-7 w-[228px]`}>
        <span className={`min-w-0 flex-1 truncate ${motif ? "text-xs text-[var(--toolbar-icon)]" : MUTED}`}>
          {motif ? `Motif: ${motif.name}` : "No motif"}
        </span>
        {cause === null ? (
          <Button icon={Shapes} onClick={() => onEdit(field, "set")}>
            Set motif
          </Button>
        ) : null}
        {motif ? (
          <Tooltip side="bottom" offset={6} content="Clear motif">
            <button type="button" aria-label="Clear motif" className={SEED_BUTTON} onClick={() => onEdit(field, "clear")}>
              <X {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
      </div>
    );
  };
  // `0160` UX 26.5: the Fill pattern group of the six fills.
  const fillPatternGroup = () => {
    const pattern = (body.fields.fillPattern ?? {}) as Record<string, unknown>;
    const values = { "fill_pattern.spacing_x_mm": pattern.spacingX, "fill_pattern.spacing_y_mm": pattern.spacingY };
    return (
      <div className="flex flex-col gap-1">
        <div aria-hidden className={HAIRLINE_LOOK} />
        <p className={HEADING}>Fill pattern</p>
        {motifRow("fill_pattern.motif")}
        {motifOf(body.fields.motif) ? (
          <>
            <div className={ROW}>
              {field(SPACING_X, values)}
              {field(SPACING_Y, values)}
            </div>
            <PresetStrip
              label="Mode"
              cells={PATTERN_MODES}
              value={text(pattern.mode ?? "add")}
              onPress={(id) => onEdit("fill_pattern.mode", id)}
              onReturnFocus={onReturnToRow}
              width="w-[228px]"
            />
          </>
        ) : null}
      </div>
    );
  };
  // `0160` UX 26.7: the sett, one row per stripe (colour, Width, remove; Alt+Up and Alt+Down
  // move it), then + Stripe.
  const settList = () => {
    const sett = settOf(body.fields.sett);
    return (
      <div className="flex flex-col gap-1">
        <p className={HEADING}>Sett</p>
        <div role="list" aria-label="Sett" className="flex flex-col gap-1">
          {sett.map((stripe, at) => (
            // Two lines per stripe, so nothing passes the 228 px body (UX review 2026-12 P1 4).
            <div
              key={at}
              role="listitem"
              className={`flex flex-col gap-1 rounded-[5px] ${armedStripe === at ? "bg-[var(--destructive-soft)]" : ""}`}
              onKeyDown={(event) => {
                if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
                  event.preventDefault();
                  onEdit(event.key === "ArrowUp" ? "sett.up" : "sett.down", String(at));
                }
              }}
            >
              <ThreadPick hex={stripe.colour} colour={hsv} onCommit={(hex) => onEdit(`sett.colour.${at}`, hex)} onReturnFocus={onReturnToRow} />
              <div className={ROW}>
              {field({ key: `sett.width.${at}`, label: "Width", unit: "mm", unitWords: MM, width: 112 }, { [`sett.width.${at}`]: stripe.widthMm })}
              {sett.length > 1 ? (
                <RowTrash
                  target={`sett-${at}`}
                  armed={armedStripe === at}
                  label={armedStripe === at ? `Press again to remove stripe ${at + 1}` : `Remove stripe ${at + 1}`}
                  tip={armedStripe === at ? "Press again to remove" : "Remove"}
                  onPress={() => {
                    if (armedStripe === at) {
                      setArmedStripe(null);
                      onEdit("sett.remove", String(at));
                    } else {
                      setArmedStripe(at);
                    }
                  }}
                />
              ) : null}
              </div>
            </div>
          ))}
        </div>
        <Button icon={Plus} className="w-fit" onClick={() => onEdit("sett.add", "")}>
          Stripe
        </Button>
      </div>
    );
  };
  let content;
  if (body.family === "plotter") {
    // `0159` 7.2, 19.4 and 20.4: the kind's numbers; on a Design Space page the kind's strip.
    const setsNumbers = body.fields.setsNumbers === true;
    const strip = plotterStrip(body.fields.strip);
    // `0159` UX 22.2: a two-carriage GPGL row's Carriage strip and the line of what the file writes.
    const carriage = plotterStrip(body.fields.carriage);
    const writes = typeof body.fields.writes === "string" ? body.fields.writes : null;
    // `0159` UX 26.1 (C46): the Depth strip above the numbers, Through pressure under it while
    // Cut through is picked on a page that writes Pressure.
    const depth = plotterStrip(body.fields.depthStrip);
    const direction = plotterStrip(body.fields.weedDirection);
    const strips = (s: PlotterStrip) => (
      <PresetStrip
        label={s.label}
        cells={s.cells.map((c) => ({ id: c.id, label: c.label, tooltip: c.label, content: c.label }))}
        value={s.value}
        onPress={(id) => onEdit(s.field, id)}
        onReturnFocus={onReturnToRow}
        width="w-[228px]"
      />
    );
    const boxOn = body.fields.weeding_box === true;
    const linesOn = body.fields.weeding_lines === true;
    content = (
      <>
        {material && (material.entries.length > 0 || material.currentId !== null) ? (
          <MaterialPick
            subject={row.name}
            value={material.value}
            mixed={false}
            currentId={material.currentId}
            entries={material.entries.map((e) => ({ id: e.id, name: e.name, thicknessMm: e.thicknessMm, kinds: [] }))}
            disabledFor={(id) => material.entries.find((e) => e.id === id)?.disabled ?? null}
            onPick={(id) => onEdit("material", id)}
          />
        ) : null}
        {carriage ? (
          <PresetStrip
            label={carriage.label}
            cells={carriage.cells.map((c) => ({ id: c.id, label: c.label, tooltip: c.label, content: c.label }))}
            value={carriage.value}
            onPress={(id) => onEdit(carriage.field, id)}
            onReturnFocus={onReturnToRow}
            width="w-[228px]"
          />
        ) : null}
        {depth ? strips(depth) : null}
        {body.fields.throughPressure === true ? field(THROUGH_PRESSURE, body.fields) : null}
        {rows(plotterLines(body.kind, setsNumbers, body.fields.pressure !== null), body.fields)}
        {writes ? <p className="text-[11px] text-[var(--panel-muted-fg)]">{writes}</p> : null}
        {strip ? (
          <PresetStrip
            label={strip.label}
            cells={strip.cells.map((c) => ({ id: c.id, label: c.label, tooltip: c.label, content: c.label }))}
            value={strip.value}
            onPress={(id) => onEdit(strip.field, id)}
            onReturnFocus={onReturnToRow}
            width="w-[228px]"
            fixedRows={strip.breakAfter.length > 0 ? { breakAfter: strip.breakAfter } : undefined}
          />
        ) : null}
        {direction ? (
          <div className="flex flex-col gap-1">
            <div aria-hidden className={HAIRLINE_LOOK} />
            <p className={HEADING}>Weeding</p>
            <ToggleButton
              icon={Square}
              label="Box"
              pressed={boxOn}
              onPressedChange={(on) => onEdit("weeding_box", on ? "true" : "false")}
              onReturnFocus={onReturnToRow}
            />
            <ToggleButton
              icon={Grid3x3}
              label="Weed lines"
              pressed={linesOn}
              onPressedChange={(on) => onEdit("weeding_lines", on ? "true" : "false")}
              onReturnFocus={onReturnToRow}
            />
            {boxOn || linesOn ? field(WEED_MARGIN, body.fields) : null}
            {linesOn ? (
              <>
                {strips(direction)}
                {rows([[WEED_SPACING, WEED_GAP]], body.fields)}
              </>
            ) : null}
          </div>
        ) : null}
      </>
    );
  } else if (body.family === "embroidery") {
    const lines = EMBROIDERY[body.kind] ?? [];
    const tiles = tilesOf(body.fields.tiles);
    const centre = itemCentreOf(body.fields.itemCentre);
    content = (
      <>
        {body.kind === "tartan" ? null : (
          <ThreadPick
            hex={text(body.fields.thread ?? row.thread)}
            colour={hsv}
            onCommit={(hex) => onEdit("thread", hex)}
            onReturnFocus={onReturnToRow}
          />
        )}
        {body.kind === "pattern_stitch" ? (
          <>
            {motifRow("motif")}
            {rows(lines, body.fields)}
          </>
        ) : body.kind === "cross_stitch" ? (
          <>
            {rows(lines, body.fields)}
            <PresetStrip
              label="Method"
              cells={CROSS_METHODS}
              value={text(body.fields.method)}
              onPress={(id) => onEdit("method", id)}
              onReturnFocus={onReturnToRow}
              width="w-[228px]"
            />
          </>
        ) : body.kind === "tartan" ? (
          <>
            {settList()}
            <ToggleButton
              icon={FlipHorizontal2}
              label="Symmetric"
              pressed={body.fields.symmetric === true}
              onPressedChange={(on) => onEdit("symmetric", on ? "true" : "false")}
              onReturnFocus={onReturnToRow}
            />
            {rows(lines, body.fields)}
          </>
        ) : body.kind === "running" ? (
          <>
            {rows(lines, body.fields)}
            <PresetStrip
              label="Repeats"
              cells={["1", "3", "5"].map((n) => ({ id: n, label: `${n} ×`, tooltip: `${n} ×`, content: `${n} ×` }))}
              value={text(body.fields.repeats)}
              onPress={(id) => onEdit("repeats", id)}
              onReturnFocus={onReturnToRow}
              width="w-[228px]"
            />
          </>
        ) : body.kind === "e_stitch" ? (
          <>
            {rows(lines, body.fields)}
            <PresetStrip
              label="Side"
              cells={STITCH_SIDES}
              value={text(body.fields.side)}
              onPress={(id) => onEdit("side", id)}
              onReturnFocus={onReturnToRow}
              width="w-[228px]"
            />
          </>
        ) : body.kind === "ripple" ? (
          <>
            {rows(lines, body.fields)}
            {typeof body.fields.placed === "string" ? <p className={PLACED}>{body.fields.placed}</p> : null}
            <PresetStrip
              label="Direction"
              cells={RIPPLE_DIRECTIONS}
              value={text(body.fields.direction)}
              onPress={(id) => onEdit("direction", id)}
              onReturnFocus={onReturnToRow}
              width="w-[228px]"
            />
            {field(RIPPLE_LENGTH, body.fields)}
          </>
        ) : body.kind === "tatami" ? (
          <>
            {rows(lines, body.fields)}
            {fillBlock(body.kind, body.fields)}
          </>
        ) : body.kind === "contour" ? (
          <>
            {rows(lines, body.fields)}
            <PresetStrip
              label="Strategy"
              cells={CONTOUR_STRATEGIES}
              value={text(body.fields.strategy)}
              onPress={(id) => onEdit("strategy", id)}
              onReturnFocus={onReturnToRow}
              width="w-[228px]"
              fixedRows={{ breakAfter: ["single_spiral"] }}
            />
            <PresetStrip
              label="Join"
              cells={JOINS}
              value={text(body.fields.join)}
              onPress={(id) => onEdit("join", id)}
              onReturnFocus={onReturnToRow}
              width="w-[228px]"
            />
            <ToggleButton
              icon={RotateCw}
              label="Clockwise"
              pressed={body.fields.clockwise === true}
              onPressedChange={(on) => onEdit("clockwise", on ? "true" : "false")}
              onReturnFocus={onReturnToRow}
            />
            {fillBlock(body.kind, body.fields)}
          </>
        ) : body.kind === "guided" ? (
          <>
            <PresetStrip
              label="Strategy"
              cells={GUIDED_STRATEGIES}
              value={text(body.fields.strategy)}
              onPress={(id) => onEdit("strategy", id)}
              onReturnFocus={onReturnToRow}
              width="w-[228px]"
            />
            {rows(lines, body.fields)}
            {fillBlock(body.kind, body.fields)}
          </>
        ) : body.kind === "meander" ? (
          <>
            <OutputPick
              label="Pattern"
              value={text(body.fields.pattern)}
              valueText={tiles.find((t) => t.id === body.fields.pattern)?.name ?? text(body.fields.pattern)}
              valueGlyph={(() => {
                const picked = tiles.find((t) => t.id === body.fields.pattern);
                return picked ? <TilePreview lines={picked.lines} /> : undefined;
              })()}
              options={tiles.map((t) => ({ id: t.id, name: t.name, pickable: true, note: null, glyph: <TilePreview lines={t.lines} /> }))}
              buttonRef={patternButton}
              openRequest={0}
              onPick={(id) => onEdit("pattern", id)}
              onReturnFocus={onReturnToRow}
              dataName="meander-pattern"
            />
            {rows(lines, body.fields)}
            <div className={ROW}>
              {field(SEED, body.fields)}
              <Tooltip side="bottom" offset={6} content="Re-roll seed">
                <button type="button" aria-label="Re-roll seed" className={SEED_BUTTON} onClick={() => onEdit("seed", "next")}>
                  <Dices {...GLYPH} aria-hidden />
                </button>
              </Tooltip>
            </div>
            {fillBlock(body.kind, body.fields)}
          </>
        ) : body.kind === "circular" ? (
          <>
            {rows(lines, body.fields)}
            {fillBlock(body.kind, body.fields)}
            {centre ? (
              <div className="flex flex-col gap-1">
                <div aria-hidden className={HAIRLINE_LOOK} />
                <div className={ROW}>
                  <span className={PLACED}>{centre.own ? "Own centre" : "Centroid"}</span>
                  {centre.own ? (
                    <Tooltip side="bottom" offset={6} content="Reset centre">
                      <button type="button" aria-label="Reset centre" className={SEED_BUTTON} onClick={() => onEdit("reset_centre", "")}>
                        <RotateCcw {...GLYPH} aria-hidden />
                      </button>
                    </Tooltip>
                  ) : null}
                </div>
              </div>
            ) : null}
          </>
        ) : body.kind === "gradient" ? (
          rows(lines, body.fields)
        ) : body.kind === "satin_column" ? (
          <>
            {field(SATIN_SPACING, body.fields)}
            {field(PULL, body.fields)}
            {body.fields.holdsOutlineText === true ? field(MAX_WIDTH, body.fields) : null}
            <p className={HEADING}>Short stitches</p>
            <div className={ROW}>
              {field(SHORT_INSET, body.fields)}
              {field(SHORT_DISTANCE, body.fields)}
            </div>
            <p className={HEADING}>Underlay</p>
            {UNDERLAYS.map((u) => (
              <div key={u.key} className="flex flex-col gap-1">
                <ToggleButton
                  icon={u.icon}
                  label={u.label}
                  pressed={body.fields[u.key] === true}
                  onPressedChange={(on) => onEdit(u.key, on ? "true" : "false")}
                  onReturnFocus={onReturnToRow}
                />
                {switchLine(u.key, body.fields[u.key] === true)}
                {body.fields[u.key] === true ? <div className={ROW}>{u.fields.map((f) => field(f, body.fields))}</div> : null}
              </div>
            ))}
          </>
        ) : (
          rows(lines, body.fields)
        )}
        {FILL_PATTERN_KINDS.has(body.kind) ? fillPatternGroup() : null}
        {resetToFabric}
        {orderBlock(sewingOf(body.fields.sewing))}
        {itemPart(itemSewingOf(body.fields.itemSewing))}
      </>
    );
  } else {
    const values = body.fields;
    const passes = Number(values.passes ?? 0);
    const drill = body.kind === "drill";
    const carve = body.kind === "vcarve";
    const tabs =
      body.kind === "profile" ? (
        <div className="flex flex-col gap-1">
          <div aria-hidden className={HAIRLINE_LOOK} />
          <div className="flex h-6 items-center gap-1 text-xs font-semibold text-[var(--toolbar-icon)]">
            <TabsGlyph size={SMALL_ICON_PX} />
            Tabs
          </div>
          <div className={ROW}>
            {field(TAB_COUNT, values)}
            {field(TAB_WIDTH, values)}
          </div>
          {field(TAB_HEIGHT, values)}
          <ToggleButton
            icon={SquareDashed}
            label="Skip inner shapes"
            pressed={values.tab_skip_inner === true}
            onPressedChange={(on) => onEdit("tab_skip_inner", on ? "true" : "false")}
            onReturnFocus={onReturnToRow}
          />
          {typeof values.tabsPlaced === "string" ? <p className={PLACED}>{values.tabsPlaced}</p> : null}
        </div>
      ) : null;
    const typed = values.feedTyped === true || values.plungeTyped === true || values.rpmTyped === true;
    // The Safe range is steady on every CNC row while a CNC material is picked (UX 8.1).
    const safeRange = values.safeRangeShown === true;
    const safeRangeLine = typeof values.safeRangeLine === "string" ? values.safeRangeLine : null;
    const rpmLine = typeof values.rpmLine === "string" ? values.rpmLine : null;
    // `specs/hhhm-cnc-materials` 5, 6: the Source line under a number; absent on an older session.
    const feedLine = typeof values.feedLine === "string" ? values.feedLine : null;
    const plungeLine = typeof values.plungeLine === "string" ? values.plungeLine : null;
    const direction = (
      <PresetStrip
        label="Direction"
        cells={[
          { id: "conventional", label: "Conventional", tooltip: "Conventional", content: "Conventional" },
          { id: "climb", label: "Climb", tooltip: "Climb", content: "Climb" },
        ]}
        value={text(values.direction)}
        onPress={(id) => onEdit("direction", id)}
        onReturnFocus={onReturnToRow}
        width="w-[228px]"
      />
    );
    // `0161` 28.1: Offset, the Clearing strip, the fields of the chosen clearing (the others
    // hidden with their values kept, N58), Leave and the Direction where the cuts run along.
    const pocketFields = (v: Record<string, unknown>) => {
      const clearing = text(v.clearing) || "rings";
      const finish = v.finish !== false;
      const rings = clearing === "rings" || (clearing === "plunge" && finish);
      return (
        <>
          {field(OFFSET, v)}
          <PresetStrip label="Clearing" cells={CLEARINGS} value={clearing} onPress={(id) => onEdit("clearing", id)} onReturnFocus={onReturnToRow} width="w-[228px]" />
          {rings ? field(STEP_OVER, v) : null}
          {clearing === "adaptive" ? field(ENGAGEMENT, v) : null}
          {clearing === "plunge" ? (
            <>
              {field(SPACING, v)}
              {/* "Grid" and "Staggered" do not fit side by side in 112 px: the strip takes its own line. */}
              <PresetStrip label="Pattern" cells={PATTERNS} value={text(v.pattern) || "grid"} onPress={(id) => onEdit("pattern", id)} onReturnFocus={onReturnToRow} width="w-[228px]" />
              <ToggleButton icon={Layers} label="Finish" pressed={finish} onPressedChange={(on) => onEdit("finish", on ? "true" : "false")} onReturnFocus={onReturnToRow} />
            </>
          ) : null}
          {field(LEAVE, v)}
          {clearing === "adaptive" || rings ? direction : null}
        </>
      );
    };
    content = (
      <>
        <ToolPick tools={body.tools} value={text(values.tool)} onPick={(id) => onEdit("tool", id)} onReturnFocus={onReturnToRow} />
        {body.kind === "profile" ? (
          <PresetStrip
            label="Side"
            cells={SIDES}
            value={text(values.side)}
            onPress={(id) => onEdit("side", id)}
            onReturnFocus={onReturnToRow}
            width="w-[228px]"
          />
        ) : null}
        {FLAT_KINDS.has(body.kind) ? (
          flatFields({
            kind: body.kind,
            values,
            field,
            depth: (
              <div className={ROW}>
                {field(DEPTH, values)}
                {passes > 0 ? <span className={`${MUTED} pl-1`}>{countLine(passes, true)}</span> : null}
              </div>
            ),
            stepOver: field(STEP_OVER, values),
            leave: field(LEAVE, values),
            direction,
            onEdit,
            onReturnFocus: onReturnToRow,
          })
        ) : carve ? (
          <>
            {field(MAX_DEPTH, values)}
            {/* `0161` 27.2: the deliberate exception, directly under Max depth; off by default. */}
            <ToggleButton
              icon={ArrowDownToLine}
              label="Go deeper than the bit"
              pressed={values.go_deeper === true}
              onPressedChange={(on) => onEdit("go_deeper", on ? "true" : "false")}
              onReturnFocus={onReturnToRow}
            />
          </>
        ) : (
          <div className={ROW}>
            {field(DEPTH, values)}
            {drill ? field(PECK, values) : null}
            {!drill && passes > 0 ? <span className={`${MUTED} pl-1`}>{countLine(passes, body.kind === "pocket")}</span> : null}
          </div>
        )}
        {FLAT_KINDS.has(body.kind) ? null : body.kind === "pocket" ? pocketFields(values) : drill || carve ? null : direction}
        {safeRange ? (
          <div className="flex flex-col">
            <div className="flex items-start gap-1">
              {field(SAFE_RANGE, values, safeRangeLine)}
              <CncInfoButton entry="safe range" origin={operationOrigin(rowKey, "safe range")} />
            </div>
            <CncResultLines values={values} />
          </div>
        ) : null}
        {rpmLine === null ? null : (
          <div className="flex flex-col">
            {field(SPINDLE, values, rpmLine)}
            <CncReasonLines lines={values.rpmReasons} />
          </div>
        )}
        {drill ? null : (
          <div className="flex flex-col">
            {field(FEED, values, feedLine)}
            <CncReasonLines lines={values.feedReasons} />
          </div>
        )}
        {!drill && feedLine === null && values.feedTyped === true ? <p className={MUTED}>Tool {text(values.toolFeed)}</p> : null}
        <div className="flex flex-col">
          {field(PLUNGE, values, plungeLine)}
          <CncReasonLines lines={values.plungeReasons} />
        </div>
        {plungeLine === null && values.plungeTyped === true ? <p className={MUTED}>Tool {text(values.toolPlunge)}</p> : null}
        <CncStepDown values={values} drill={drill} />
        {tabs}
        {typed ? (
          <Button icon={RotateCcw} className="w-fit" onClick={() => onEdit("reset_to_tool", "")}>
            {typeof values.resetLabel === "string" ? values.resetLabel : "Reset to tool"}
          </Button>
        ) : null}
        {values.safeRangeOwn === true ? (
          <Button icon={RotateCcw} className="w-fit" onClick={() => onEdit("safe_range_pct", "")}>
            Reset to page
          </Button>
        ) : null}
      </>
    );
  }
  return (
    // Every control of an unfolded row spans the 228 px body (UX review 2026-12 P2 8).
    <div ref={box} className="flex w-[228px] flex-col gap-2 py-2">
      {content}
    </div>
  );
}
