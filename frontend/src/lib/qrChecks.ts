/**
 * The Checks group of a QR code as the panel shows it (`specs/0170-qr-studio` slice 4, UX notes
 * section 15): the statements the session worked out, and the conditions fields' scale. The words
 * of every statement are Rust's; this file only reads them and does the arithmetic of a field.
 */

export type CheckState = "not_run" | "passed" | "warning" | "failed" | "not_available";

export interface WhyLine {
  id: string;
  text: string;
}

export interface Statement {
  state: CheckState;
  why: WhyLine[];
}

/** The seven conditions as the session stores them (0 is off for every one). */
export interface ScanConditions {
  rotation: number;
  tilt: number;
  growth: number;
  blur: number;
  contrast_loss: number;
  downsample: number;
  noise: number;
}

export interface QrChecks {
  encoding: Statement;
  decoder: Statement;
  manufacturing: Statement;
  /** What the decoder read back, `null` unless it read a code (a secret is never in it). */
  decoded: string | null;
  decodedMasked: string | null;
  conditions: ScanConditions;
}

/** One condition's field: its range, step and the unit it shows. */
export interface ConditionField {
  key: keyof ScanConditions;
  label: string;
  unit: string;
  unitWords: string;
  min: number;
  max: number;
  /** One arrow key, and with Shift. */
  step: number;
  large: number;
  /** The field's value for "off" (the session stores 0; downsampling's 10 is the whole raster). */
  off: number;
  signed: boolean;
}

/** The fields in the fixed order of the pipeline (ADR 0108 amendment A4, UX notes 15.5). */
export const CONDITION_FIELDS: readonly ConditionField[] = [
  { key: "rotation", label: "Rotation", unit: "°", unitWords: "degrees", min: -180, max: 180, step: 1, large: 15, off: 0, signed: true },
  { key: "tilt", label: "Tilt", unit: "°", unitWords: "degrees", min: 0, max: 60, step: 1, large: 10, off: 0, signed: false },
  { key: "growth", label: "Module growth", unit: "%", unitWords: "percent", min: -40, max: 40, step: 1, large: 10, off: 0, signed: true },
  { key: "blur", label: "Blur", unit: "px", unitWords: "pixels", min: 0, max: 10, step: 1, large: 2, off: 0, signed: false },
  { key: "contrast_loss", label: "Contrast loss", unit: "%", unitWords: "percent", min: 0, max: 90, step: 1, large: 10, off: 0, signed: false },
  { key: "downsample", label: "Downsampling", unit: "px per module", unitWords: "pixels per module", min: 1, max: 10, step: 1, large: 3, off: 10, signed: false },
  { key: "noise", label: "Noise", unit: "", unitWords: "levels", min: 0, max: 64, step: 1, large: 8, off: 0, signed: false },
];

/** The field's value for the session's stored value: the stored 0 of downsampling is the field's 10. */
export function fieldValue(field: ConditionField, stored: number): number {
  return field.key === "downsample" && stored === 0 ? field.off : stored;
}

/** The stored value for the field's value: downsampling's 10 (the whole raster) is stored as 0. */
export function storedValue(field: ConditionField, shown: number): number {
  const clamped = Math.min(field.max, Math.max(field.min, Math.round(shown)));
  return field.key === "downsample" && clamped >= field.off ? 0 : clamped;
}

/** Whether the field's value is the off one (the field then shows "Off"). */
export function isOff(field: ConditionField, shown: number): boolean {
  return shown === field.off;
}

/** The text a field shows. */
export function fieldText(field: ConditionField, shown: number): string {
  return isOff(field, shown) ? "Off" : `${field.signed && shown > 0 ? "+" : ""}${shown}`;
}

/** The position along the field, 0 to 1, of the value `shown`. */
export function fieldPosition(field: ConditionField, shown: number): number {
  return (shown - field.min) / (field.max - field.min);
}

/** The position of the zero mark of a signed field, `null` for the others. */
export function zeroPosition(field: ConditionField): number | null {
  return field.signed ? fieldPosition(field, 0) : null;
}

/** The value at position `p` (0 to 1) on a grid: whole numbers, in tens on the coarse grid. */
export function fieldAt(field: ConditionField, p: number, grid: "normal" | "coarse" | "fine"): number {
  const raw = field.min + (field.max - field.min) * Math.min(1, Math.max(0, p));
  const unit = grid === "coarse" ? field.large : 1;
  return Math.min(field.max, Math.max(field.min, Math.round(raw / unit) * unit));
}

/** `steps` arrow-key steps from `shown`. */
export function fieldStep(field: ConditionField, shown: number, steps: number, grid: "normal" | "coarse" | "fine"): number {
  const step = grid === "coarse" ? field.large : field.step;
  return Math.min(field.max, Math.max(field.min, shown + steps * step));
}

/** The number a typed text means, `null` when it is none. */
export function fieldParse(text: string): number | null {
  const trimmed = text.trim().replace(",", ".");
  if (/^off$/i.test(trimmed)) {
    return 0;
  }
  return /^[-+]?\d+(\.\d+)?$/.test(trimmed) ? Number(trimmed) : null;
}

/** How many conditions are on, for the muted count beside the disclosure ("2 on"; empty for none). */
export function conditionCount(conditions: ScanConditions): string {
  const on = CONDITION_FIELDS.filter((field) => conditions[field.key] !== 0).length;
  return on === 0 ? "" : `${on} on`;
}

/** The glyph name of a state, from the look table (UX notes 15.2). */
export const STATE_GLYPH: Record<CheckState, "CircleCheck" | "TriangleAlert" | "CircleX" | "CircleDashed" | "CircleMinus"> = {
  passed: "CircleCheck",
  warning: "TriangleAlert",
  failed: "CircleX",
  not_run: "CircleDashed",
  not_available: "CircleMinus",
};

/** The state word. */
export const STATE_WORD: Record<CheckState, string> = {
  passed: "Passed",
  warning: "Warning",
  failed: "Failed",
  not_run: "Not run",
  not_available: "Not available",
};

/** The checks of the panel JSON's `checks`, `null` for a value that is none. */
export function decodeChecks(raw: unknown): QrChecks | null {
  if (typeof raw !== "object" || raw === null) {
    return null;
  }
  const value = raw as Record<string, unknown>;
  const statement = (name: string): Statement | null => {
    const found = value[name] as { state?: unknown; why?: unknown } | undefined;
    if (!found || typeof found.state !== "string" || !Array.isArray(found.why)) {
      return null;
    }
    return { state: found.state as CheckState, why: found.why as WhyLine[] };
  };
  const encoding = statement("encoding");
  const decoder = statement("decoder");
  const manufacturing = statement("manufacturing");
  if (!encoding || !decoder || !manufacturing) {
    return null;
  }
  const stored = (value.conditions ?? {}) as Partial<ScanConditions>;
  const conditions = Object.fromEntries(CONDITION_FIELDS.map((field) => [field.key, stored[field.key] ?? 0])) as unknown as ScanConditions;
  return {
    encoding,
    decoder,
    manufacturing,
    decoded: typeof value.decoded === "string" ? value.decoded : null,
    decodedMasked: typeof value.decoded_masked === "string" ? value.decoded_masked : null,
    conditions,
  };
}
