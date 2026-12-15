/**
 * The one decoder of the Style tab's Adjustments group JSON (`specs/0135-image-optimisation`
 * criteria 1, 2, 9, 25 to 30, 59; `ux-notes.md` §3): `curvyo-editor-wasm/src/session/image_adjust/view.rs`
 * builds it, and every field is checked here at runtime. No cast: a value of the wrong shape
 * decodes to `null`, and the group shows nothing rather than a guess; `null` from the session is
 * the group absent (not exactly one image or image clone selected). The Rust contract test reads
 * the same fixtures (`curvyo-editor-wasm/tests/fixtures/adjustments_view/`).
 */
import { type DitherSettings, decodeDitherSettings, isObject } from "./operationSettingsView.ts";

/** The preset keys in strip order: Laser (auto) first, Expert, then the two behind Expert
 * (`specs/cb8k` criterion 24). */
export const PRESET_KEYS = [
  "laser_auto",
  "photo",
  "graphics",
  "black_white",
  "line_art",
  "expert",
  "dot_raster",
  "newspaper",
] as const;

/** One preset key, as `pick_adjust_preset` takes it. */
export type PresetKey = (typeof PRESET_KEYS)[number];

/** The step kinds in pipeline order, as `add_adjust_step` takes them. */
export const STEP_KINDS = [
  "crop",
  "resize",
  "channel_mix",
  "denoise",
  "laser_grey",
  "levels",
  "curves",
  "local_contrast",
  "contours",
  "sharpen",
  "upscale",
  "ai_denoise",
  "remove_background",
] as const;

/** The AI step kinds (slice 3), each run by a downloaded model. */
export const AI_KINDS = ["upscale", "ai_denoise", "remove_background"] as const;

/** The model kinds the AI steps run (`curvyo-imageai-core` `ModelKind`). */
export const MODEL_KINDS = ["background", "upscale", "denoise"] as const;

/** One model kind. */
export type ModelKindKey = (typeof MODEL_KINDS)[number];

/** One step kind, also its glyph's name. */
export type StepKindKey = (typeof STEP_KINDS)[number];

/** One cell of the Preset strip. */
export interface PresetCell {
  key: PresetKey;
  /** The visible cell text ("Dot raster"). */
  cell: string;
  /** The accessible name, the full name. */
  name: string;
  /** "<full name> · Dither: <mode>". */
  tooltip: string;
  pressed: boolean;
  /** Expert while Dot raster or Newspaper is pressed: the open group (`specs/cb8k` criterion 24). */
  openGroup: boolean;
}

/** The Strength row (criterion 26): whole percent. */
export interface Strength {
  value: number;
  /** The refusal of a typed value out of range. */
  range: string;
}

/** One number field of a step row, in its shown unit. */
export interface StepField {
  /** The key `edit_adjust_field` takes. */
  key: string;
  label: string;
  /** "%", "mm", empty for Gamma. */
  unit: string;
  value: number;
  decimals: number;
  /** Where the Value field's bar starts and ends, in the shown unit (`specs/cb8k` criterion 29). */
  min: number;
  max: number;
  range: string;
}

/** One cell of a Channel mix row's Channel preset strip. */
export interface ChannelPreset {
  /** The visible cell text ("Red"). */
  cell: string;
  /** The accessible name ("Red filter"). */
  name: string;
  pressed: boolean;
}

/** The download or the Run in progress, with Cancel (`ux-notes.md` §8). */
export interface AiProgress {
  /** "Downloading 21 of 64 MB" or "Running · 62 %". */
  line: string;
  /** 0 to 1. */
  fraction: number;
}

/** The body of an AI step row (`ux-notes.md` §8, criteria 47, 48, 63 to 66). */
export interface AiBody {
  kind: "ai";
  /** The model the Run needs. */
  model: ModelKindKey;
  /** "Run" or "Try again". */
  run: string;
  /** The consent line before the first download; the body shows Cancel and Download. */
  consent: string | null;
  progress: AiProgress | null;
  /** The model's state line, `null` when ready. */
  state: string | null;
  /** The state line is an alert (checksum). */
  alert: boolean;
  /** The model is on this device: the Storage line offers Remove (criterion 64). */
  modelReady: boolean;
  /** "Stored result 2.1 MB". */
  stored: string | null;
  /** "Out of date. The stored result still burns." */
  outOfDate: string | null;
  /** Upscale's size line or its refusal. */
  sizeLine: string | null;
  sizeRefused: boolean;
  /** The refusal of the last Run (a limit). */
  refusal: string | null;
}

/** The body of a Curves, Channel mix, Resize or AI row beyond its plain fields. */
export type StepBody =
  | { kind: "curve"; points: [number, number][] }
  | { kind: "channel_mix"; presets: ChannelPreset[] }
  | { kind: "resize"; heightPx: number; line: string }
  | AiBody;

/** One step row, manual or derived. */
export interface StepRow {
  /** The row's index in the stored stack; `null` for a derived row. */
  index: number | null;
  /** "unknown" for a step this build cannot run (unknown kind or damaged field). */
  kind: StepKindKey | "unknown";
  name: string;
  enabled: boolean;
  /** The preset runs instead of it (criterion 30). */
  presetInUse: boolean;
  /** It cannot run: trash only. */
  unknown: boolean;
  /** Line 2 folded. */
  line: string;
  /** Empty for an unknown or derived row. */
  fields: StepField[];
  up: boolean;
  down: boolean;
  accessibleName: string;
  /** A Levels row's histogram of its input (criterion 16): 256 bars, black to white, each 0 to
   * 255 of the tallest; `null` for other rows and an unreadable picture. */
  histogram: number[] | null;
  /** The graph or strip of a Curves, Channel mix or Resize row; `null` for the others. */
  body: StepBody | null;
}

/** The Remove background toggle of Laser (auto) (`specs/cb8k` criteria 21 to 23). */
export interface BackgroundToggle {
  /** The stack holds a switched-on Remove background step. */
  pressed: boolean;
  /** The row of that step; `null` before the first press. */
  row: number | null;
  /** The consent line while asking before the first download, nothing written yet. */
  consent: string | null;
  /** The step's state row while pressed. */
  body: AiBody | null;
}

/** The derived block of a preset (criterion 28). */
export interface Derived {
  /** "From preset Photo, Strength 50 %". */
  line: string;
  rows: StepRow[];
}

/** One button of the add toolbar. */
export interface AddButton {
  kind: StepKindKey;
  /** "Add Levels". */
  name: string;
}

/** The Adjustments group of the selected picture. */
export interface AdjustmentsView {
  /** Restore original is greyed, never hidden (criterion 59). */
  restoreEnabled: boolean;
  /** Paste adjustments is greyed until a Copy (criterion 10). */
  pasteEnabled: boolean;
  /** The Crop row the Crop bar edits ("Crop on the canvas" pressed), or `null`. */
  cropBarRow: number | null;
  beforeAfterOpen: boolean;
  /** "Not engraved yet", "Numbers for Image 1, 0.10 mm" or `null`. */
  stateLine: string | null;
  /** The alert line when steps did not fit the memory of a run (criterion 56), or `null`. */
  memoryLine: string | null;
  presets: PresetCell[];
  /** The picture's own Dither strip and its mode's fields (`ux-notes.md` §3.10). */
  dither: DitherSettings;
  /** `null` with Expert (hidden, the value kept). */
  strength: Strength | null;
  /** `null` with Expert. */
  derived: Derived | null;
  /** The Remove background toggle; `null` for any preset but Laser (auto). */
  background: BackgroundToggle | null;
  /** Row 1 of the add toolbar; empty while a preset is active. */
  addTone: AddButton[];
  /** Row 2: Crop, Resize, Upscale, AI denoise, Remove background, shown with any preset. */
  addGeometry: AddButton[];
  steps: StepRow[];
  /** The clone's Adjustments override row; `null` for an image. */
  cloneRow: "original" | "own" | null;
  /** "Stored results 120 MB of 512 MB" while the document holds any (criterion 66). */
  storedResults: { line: string; warns: boolean } | null;
  /** The notice of the last edit. */
  notice: string | null;
}

function finite(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function whole(value: unknown): value is number {
  return Number.isSafeInteger(value) && (value as number) >= 0;
}

function textOrNull(value: unknown): value is string | null {
  return value === null || typeof value === "string";
}

function oneOf<T extends string>(keys: readonly T[], value: unknown): value is T {
  return (keys as readonly unknown[]).includes(value);
}

/** Every element of `value` decoded by `decode`; `null` when one is wrong or it is no list. */
function list<T>(value: unknown, decode: (v: unknown) => T | null): T[] | null {
  if (!Array.isArray(value)) return null;
  const out: T[] = [];
  for (const raw of value) {
    const item = decode(raw);
    if (item === null) return null;
    out.push(item);
  }
  return out;
}

function asPresetCell(value: unknown): PresetCell | null {
  if (
    !isObject(value) ||
    !oneOf(PRESET_KEYS, value.key) ||
    typeof value.cell !== "string" ||
    typeof value.name !== "string" ||
    typeof value.tooltip !== "string" ||
    typeof value.pressed !== "boolean" ||
    typeof value.open_group !== "boolean"
  ) {
    return null;
  }
  return {
    key: value.key,
    cell: value.cell,
    name: value.name,
    tooltip: value.tooltip,
    pressed: value.pressed,
    openGroup: value.open_group,
  };
}

function asStrength(value: unknown): Strength | null {
  if (!isObject(value) || !whole(value.value) || value.value > 100 || typeof value.range !== "string") return null;
  return { value: value.value, range: value.range };
}

function asStepField(value: unknown): StepField | null {
  if (
    !isObject(value) ||
    typeof value.key !== "string" ||
    typeof value.label !== "string" ||
    typeof value.unit !== "string" ||
    !finite(value.value) ||
    !whole(value.decimals) ||
    !finite(value.min) ||
    !finite(value.max) ||
    value.min > value.max ||
    typeof value.range !== "string"
  ) {
    return null;
  }
  return {
    key: value.key,
    label: value.label,
    unit: value.unit,
    value: value.value,
    decimals: value.decimals,
    min: value.min,
    max: value.max,
    range: value.range,
  };
}

/** The number fields of a step row (also the Crop bar's); `null` when one is of the wrong shape. */
export function decodeStepFields(value: unknown): StepField[] | null {
  return list(value, asStepField);
}

function asChannelPreset(value: unknown): ChannelPreset | null {
  if (
    !isObject(value) ||
    typeof value.cell !== "string" ||
    typeof value.name !== "string" ||
    typeof value.pressed !== "boolean"
  ) {
    return null;
  }
  return { cell: value.cell, name: value.name, pressed: value.pressed };
}

function asPoint(value: unknown): [number, number] | null {
  if (!Array.isArray(value) || value.length !== 2) return null;
  const [input, output] = value as unknown[];
  if (!whole(input) || !whole(output) || input > 100 || output > 100) return null;
  return [input, output];
}

/** A row body; `undefined` when it is of the wrong shape. */
function asStepBody(value: unknown): StepBody | null | undefined {
  if (value === null) return null;
  if (!isObject(value)) return undefined;
  if (value.kind === "curve") {
    const points = list(value.points, asPoint);
    return points === null || points.length < 2 ? undefined : { kind: "curve", points };
  }
  if (value.kind === "channel_mix") {
    const presets = list(value.presets, asChannelPreset);
    return presets === null ? undefined : { kind: "channel_mix", presets };
  }
  if (value.kind === "resize" && whole(value.height_px) && typeof value.line === "string") {
    return { kind: "resize", heightPx: value.height_px, line: value.line };
  }
  if (value.kind === "ai") return asAiBody(value) ?? undefined;
  return undefined;
}

function asAiProgress(value: unknown): AiProgress | null | undefined {
  if (value === null) return null;
  if (!isObject(value) || typeof value.line !== "string" || !finite(value.fraction)) return undefined;
  return { line: value.line, fraction: Math.min(1, Math.max(0, value.fraction)) };
}

function asAiBody(value: Record<string, unknown>): AiBody | null {
  const progress = asAiProgress(value.progress);
  if (
    !oneOf(MODEL_KINDS, value.model) ||
    typeof value.run !== "string" ||
    !textOrNull(value.consent) ||
    progress === undefined ||
    !textOrNull(value.state) ||
    typeof value.alert !== "boolean" ||
    typeof value.model_ready !== "boolean" ||
    !textOrNull(value.stored) ||
    !textOrNull(value.out_of_date) ||
    !textOrNull(value.size_line) ||
    typeof value.size_refused !== "boolean" ||
    !textOrNull(value.refusal)
  ) {
    return null;
  }
  return {
    kind: "ai",
    model: value.model,
    run: value.run,
    consent: value.consent,
    progress,
    state: value.state,
    alert: value.alert,
    modelReady: value.model_ready,
    stored: value.stored,
    outOfDate: value.out_of_date,
    sizeLine: value.size_line,
    sizeRefused: value.size_refused,
    refusal: value.refusal,
  };
}

function asBackground(value: unknown): BackgroundToggle | null | undefined {
  if (value === null) return null;
  if (
    !isObject(value) ||
    typeof value.pressed !== "boolean" ||
    !(value.row === null || whole(value.row)) ||
    !textOrNull(value.consent)
  ) {
    return undefined;
  }
  const body = value.body === null ? null : isObject(value.body) ? asAiBody(value.body) : null;
  if (value.body !== null && body === null) return undefined;
  return { pressed: value.pressed, row: value.row as number | null, consent: value.consent, body };
}

function asBudget(value: unknown): { line: string; warns: boolean } | null | undefined {
  if (value === null) return null;
  if (!isObject(value) || typeof value.line !== "string" || typeof value.warns !== "boolean") return undefined;
  return { line: value.line, warns: value.warns };
}

function asStepRow(value: unknown): StepRow | null {
  if (!isObject(value)) return null;
  const fields = list(value.fields, asStepField);
  const body = asStepBody(value.body);
  const kind = value.kind;
  if (
    !(value.index === null || whole(value.index)) ||
    !(kind === "unknown" || oneOf(STEP_KINDS, kind)) ||
    typeof value.name !== "string" ||
    typeof value.enabled !== "boolean" ||
    typeof value.preset_in_use !== "boolean" ||
    typeof value.unknown !== "boolean" ||
    typeof value.line !== "string" ||
    fields === null ||
    typeof value.up !== "boolean" ||
    typeof value.down !== "boolean" ||
    typeof value.accessible_name !== "string" ||
    !(value.histogram === null || isHistogram(value.histogram)) ||
    body === undefined
  ) {
    return null;
  }
  return {
    index: value.index,
    kind,
    name: value.name,
    enabled: value.enabled,
    presetInUse: value.preset_in_use,
    unknown: value.unknown,
    line: value.line,
    fields,
    up: value.up,
    down: value.down,
    accessibleName: value.accessible_name,
    histogram: value.histogram,
    body,
  };
}

/** 256 bars of 0 to 255. */
function isHistogram(value: unknown): value is number[] {
  return (
    Array.isArray(value) &&
    value.length === 256 &&
    value.every((bar) => whole(bar) && (bar as number) <= 255)
  );
}

function asDerived(value: unknown): Derived | null {
  if (!isObject(value) || typeof value.line !== "string") return null;
  const rows = list(value.rows, asStepRow);
  return rows === null ? null : { line: value.line, rows };
}

function asAddButton(value: unknown): AddButton | null {
  if (!isObject(value) || !oneOf(STEP_KINDS, value.kind) || typeof value.name !== "string") return null;
  return { kind: value.kind, name: value.name };
}

/** The group from its parsed JSON; `null` when absent or of the wrong shape. */
export function decodeAdjustmentsView(value: unknown): AdjustmentsView | null {
  if (!isObject(value)) return null;
  const presets = list(value.presets, asPresetCell);
  const dither = decodeDitherSettings(value.dither);
  const strength = value.strength === null ? null : asStrength(value.strength);
  const derived = value.derived === null ? null : asDerived(value.derived);
  const addTone = list(value.add_tone, asAddButton);
  const addGeometry = list(value.add_geometry, asAddButton);
  const steps = list(value.steps, asStepRow);
  const cloneRow = value.clone_row;
  const storedResults = asBudget(value.stored_results);
  const background = asBackground(value.background);
  if (
    typeof value.restore_enabled !== "boolean" ||
    typeof value.paste_enabled !== "boolean" ||
    !(value.crop_bar_row === null || whole(value.crop_bar_row)) ||
    typeof value.before_after_open !== "boolean" ||
    !textOrNull(value.state_line) ||
    !textOrNull(value.memory_line) ||
    presets === null ||
    dither === undefined ||
    (value.strength !== null && strength === null) ||
    (value.derived !== null && derived === null) ||
    addTone === null ||
    addGeometry === null ||
    steps === null ||
    !(cloneRow === null || cloneRow === "original" || cloneRow === "own") ||
    storedResults === undefined ||
    background === undefined ||
    !textOrNull(value.notice)
  ) {
    return null;
  }
  return {
    restoreEnabled: value.restore_enabled,
    pasteEnabled: value.paste_enabled,
    cropBarRow: value.crop_bar_row as number | null,
    beforeAfterOpen: value.before_after_open,
    stateLine: value.state_line,
    memoryLine: value.memory_line,
    presets,
    dither,
    strength,
    derived,
    background,
    addTone,
    addGeometry,
    steps,
    cloneRow,
    storedResults,
    notice: value.notice,
  };
}

/** The group from `adjustments_view_json`; `null` when absent or of the wrong shape. */
export function decodeAdjustmentsText(text: string): AdjustmentsView | null {
  try {
    return decodeAdjustmentsView(JSON.parse(text));
  } catch {
    return null;
  }
}
