// A QR series in the Generator block (`specs/0170-qr-studio` slice 5, UX notes section 16): the data the
// session serves for the Data and Layout groups, and the arithmetic of their Value fields. The words
// (the summary line, the row sentences, the template errors) are Rust's; here only their decoding.

import { pow10 } from "./powersOfTen.ts";

/** The Source strip: None, Counter or Table (criterion 61). */
export type SeriesSource = "none" | "counter" | "table";

export interface SeriesCounter {
  start: number;
  end: number;
  step: number;
  digits: number;
  prefix: string;
  suffix: string;
  /** "500 codes: SN-0001 to SN-0500", `null` while the counter makes no series. */
  line: string | null;
  /** The sentence under the field that breaks a rule, `null` when none. */
  error: string | null;
}

export interface SeriesColumn {
  name: string;
  /** The first row's cell, truncated, the detail of the pick list. */
  sample: string | null;
}

export interface SeriesTable {
  name: string;
  /** The table asset is not in the file: "The table is missing from this file". */
  missing: boolean;
  rows: number;
  columns: SeriesColumn[];
  /** "semicolon-separated", `null` while the table is missing. */
  delimiter: string | null;
}

export interface SeriesRowLine {
  row: number;
  text: string;
}

export interface SeriesSummary {
  rows: number;
  ok: number;
  allOk: boolean;
  /** "498 of 500 rows OK, 2 with errors." */
  text: string;
  /** At most five, in row order. */
  problems: SeriesRowLine[];
  more: number;
  shortRows: string[];
  duplicates: string | null;
  versions: string | null;
}

export interface SeriesCell {
  row: number;
  error: boolean;
  /** SVG path data of the code in millimetres, `null` for a row with an error. */
  d: string | null;
  width: number | null;
  height: number | null;
  /** The payload as the content readout words it (masked where sensitive), `null` for a blocked row. */
  payload: { text?: string; masked?: string | null } | null;
  /** The sentence of a row with an error. */
  sentence: string | null;
}

export interface SeriesPreview {
  cells: SeriesCell[];
  shown: SeriesCell | null;
  count: number;
}

export interface SeriesLabel {
  text: string;
  size: number;
}

export interface SeriesLayout {
  columns: number;
  rows: number;
  pitchX: number;
  pitchY: number;
  pitchXAuto: boolean;
  pitchYAuto: boolean;
  label: SeriesLabel | null;
  fitWarning: string | null;
}

export interface QrSeries {
  /** The code this data belongs to (a Reload reads the file picked for this code). */
  id: string;
  source: SeriesSource;
  date: string | null;
  /** Everything below is `null` while Source is None. */
  counter: SeriesCounter | null;
  table: SeriesTable | null;
  /** `serial`, `date` and every column. */
  names: string[];
  templateProblems: { key: string; entry: number | null; sentence: string }[];
  summary: SeriesSummary | null;
  /** "2 rows cannot be encoded: 17, 233. Fix or remove them.", `null` when outputs may run. */
  blocked: string | null;
  size: { rule: "largest" | "own"; line: string | null; width: number } | null;
  layout: SeriesLayout | null;
  preview: SeriesPreview | null;
}

const SOURCES: readonly SeriesSource[] = ["none", "counter", "table"];

function decodeCell(raw: unknown): SeriesCell | null {
  if (typeof raw !== "object" || raw === null) {
    return null;
  }
  const cell = raw as Record<string, unknown>;
  if (typeof cell.row !== "number") {
    return null;
  }
  return {
    row: cell.row,
    error: cell.error === true,
    d: typeof cell.d === "string" ? cell.d : null,
    width: typeof cell.width === "number" ? cell.width : null,
    height: typeof cell.height === "number" ? cell.height : null,
    payload: typeof cell.payload === "object" && cell.payload !== null ? (cell.payload as SeriesCell["payload"]) : null,
    sentence: typeof cell.sentence === "string" ? cell.sentence : null,
  };
}

/** The decoder of the `series` member of `generated_panel_json`: `null` for no series data. */
export function decodeSeries(raw: unknown): QrSeries | null {
  if (typeof raw !== "object" || raw === null) {
    return null;
  }
  const series = raw as Record<string, any>;
  const source = SOURCES.find((s) => s === series.source);
  if (source === undefined) {
    return null;
  }
  const summary = series.summary;
  const layout = series.layout;
  const preview = series.preview;
  return {
    id: typeof series.id === "string" ? series.id : "",
    source,
    date: typeof series.date === "string" ? series.date : null,
    counter: series.counter ?? null,
    table: series.table ?? null,
    names: Array.isArray(series.names) ? series.names : [],
    templateProblems: Array.isArray(series.template_problems)
      ? series.template_problems.map((p: any) => ({ key: String(p.key), entry: typeof p.entry === "number" ? p.entry : null, sentence: String(p.sentence) }))
      : [],
    summary: summary
      ? {
          rows: summary.rows,
          ok: summary.ok,
          allOk: summary.all_ok === true,
          text: summary.text,
          problems: summary.problems ?? [],
          more: summary.more ?? 0,
          shortRows: summary.short_rows ?? [],
          duplicates: summary.duplicates ?? null,
          versions: summary.versions ?? null,
        }
      : null,
    blocked: typeof series.blocked === "string" ? series.blocked : null,
    size: series.size ?? null,
    layout: layout
      ? {
          columns: layout.columns,
          rows: layout.rows,
          pitchX: layout.pitch_x,
          pitchY: layout.pitch_y,
          pitchXAuto: layout.pitch_x_auto === true,
          pitchYAuto: layout.pitch_y_auto === true,
          label: layout.label ?? null,
          fitWarning: layout.fit_warning ?? null,
        }
      : null,
    preview: preview
      ? {
          cells: (preview.cells ?? []).map(decodeCell).filter((c: SeriesCell | null): c is SeriesCell => c !== null),
          shown: decodeCell(preview.shown),
          count: preview.count ?? 0,
        }
      : null,
  };
}

/** A series runs: Source is Counter or Table (Edit raw, Symbology, Module size and Width are read-only). */
export function isSeries(series: QrSeries | null): boolean {
  return series !== null && series.source !== "none";
}

/** One Value field of the Layout group: its range, step and how a position along the track maps to a number. */
export interface SeriesNumber {
  min: number;
  /** The end of the track, for a drag; a typed value may go to `typedMax`. */
  max: number;
  typedMax: number;
  step: number;
  decimals: number;
  unit: string;
  unitWords: string;
}

export const COLUMNS: SeriesNumber = { min: 1, max: 100, typedMax: 1000, step: 1, decimals: 0, unit: "", unitWords: "columns" };
export const PITCH: SeriesNumber = { min: 1, max: 200, typedMax: 10_000, step: 1, decimals: 1, unit: "mm", unitWords: "millimetres" };
export const LABEL_SIZE: SeriesNumber = { min: 0.5, max: 20, typedMax: 200, step: 0.5, decimals: 1, unit: "mm", unitWords: "millimetres" };

const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** A number without the noise of a float step (3.0500000000000003 is 3.05). */
const tidy = (value: number) => Number(value.toFixed(6));

/** The modifier grid of a drag or a key: coarse is ten steps, fine a tenth of a step (whole numbers stay whole). */
export type Grid = "normal" | "coarse" | "fine";

function gridStep(field: SeriesNumber, grid: Grid): number {
  if (grid === "coarse") {
    return field.step * 10;
  }
  return grid === "fine" && field.decimals > 0 ? field.step / 10 : field.step;
}

/** The number at position `p` (0 to 1) along the track, on the step grid. */
export function numberAt(field: SeriesNumber, p: number, grid: Grid = "normal"): number {
  const raw = field.min + clamp(p, 0, 1) * (field.max - field.min);
  const step = gridStep(field, grid);
  return tidy(clamp(Math.round(raw / step) * step, field.min, field.max));
}

/** The position of `value` along the track, 0 to 1. */
export function positionOfNumber(field: SeriesNumber, value: number): number {
  return clamp((value - field.min) / (field.max - field.min), 0, 1);
}

/** `value` stepped `steps` times (the modifier grid changes the step), inside the typed range. */
export function stepNumber(field: SeriesNumber, value: number, steps: number, grid: Grid = "normal"): number {
  const step = gridStep(field, grid);
  const next = value + steps * step;
  return tidy(clamp(Math.round(next / step) * step, field.min, field.typedMax));
}

/** The text of `value` without the unit. */
export function numberText(field: SeriesNumber, value: number): string {
  const text = value.toFixed(field.decimals);
  return field.decimals > 0 ? text.replace(/\.?0+$/, "") : text;
}

/** The number a typed text holds, `null` when it is none or outside the typed range. */
export function parseNumber(field: SeriesNumber, text: string): number | null {
  const value = Number(text.trim().replace(",", "."));
  if (!Number.isFinite(value) || text.trim() === "" || value < field.min || value > field.typedMax) {
    return null;
  }
  const factor = pow10(field.decimals);
  return Math.round(value * factor) / factor;
}

/** The text a pick of `name` writes into a field: `{name}` (the grammar of ADR 0111 decision 4). */
export function placeholderOf(name: string): string {
  return `{${name}}`;
}

/** An integer typed into a Counter field within plus or minus 10^15, `null` for anything else. */
export function parseCounterNumber(text: string): number | null {
  const trimmed = text.trim();
  if (!/^-?\d+$/.test(trimmed)) {
    return null;
  }
  const value = Number(trimmed);
  return Number.isSafeInteger(value) && Math.abs(value) <= 1e15 ? value : null;
}
