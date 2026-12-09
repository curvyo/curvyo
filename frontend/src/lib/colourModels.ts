/**
 * The decoder of the Picker tab's value fields (`colour_model_json`,
 * `specs/0022-color-management` R10, UX notes U29): the model, each field's whole-number text, the
 * CMYK group's name and the profile. A wrong shape decodes to `null`.
 */

export type ColourModelName = "rgb" | "hsl" | "hsv" | "cmyk";

export const MODEL_NAMES: readonly ColourModelName[] = ["rgb", "hsl", "hsv", "cmyk"];

/** The strip's cell words in order (UX notes U29). */
export const MODEL_LABELS: Record<ColourModelName, string> = { rgb: "RGB", hsl: "HSL", hsv: "HSV", cmyk: "CMYK" };

export interface ModelFieldView {
  /** The one letter inside the left edge. */
  label: string;
  /** "Stroke red". */
  name: string;
  /** The whole number as text, `""` when mixed. */
  text: string;
  /** The share of the field the bar fills, 0 to 1. */
  bar: number;
  value: number;
  max: number;
  /** `""`, `"°"` or `"%"`. */
  unit: string;
  mixed: boolean;
}

export interface ModelView {
  model: ColourModelName;
  /** The CMYK group's accessible name ("CMYK (no profile)", "CMYK, <profile>"), `""` for other models. */
  group: string;
  fields: ModelFieldView[];
  /** The loaded profile's name, `null` for none. */
  profile: string | null;
  profileFile: string;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function field(value: unknown): ModelFieldView | null {
  if (
    !isObject(value) ||
    typeof value.label !== "string" ||
    typeof value.name !== "string" ||
    typeof value.text !== "string" ||
    typeof value.bar !== "number" ||
    typeof value.value !== "number" ||
    typeof value.max !== "number" ||
    typeof value.unit !== "string" ||
    typeof value.mixed !== "boolean"
  ) {
    return null;
  }
  return {
    label: value.label,
    name: value.name,
    text: value.text,
    bar: value.bar,
    value: value.value,
    max: value.max,
    unit: value.unit,
    mixed: value.mixed,
  };
}

/** The view of `text`, or `null` on a wrong shape. */
export function decodeModelView(text: string): ModelView | null {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return null;
  }
  if (
    !isObject(value) ||
    !MODEL_NAMES.includes(value.model as ColourModelName) ||
    typeof value.group !== "string" ||
    !Array.isArray(value.fields) ||
    !(value.profile === null || typeof value.profile === "string") ||
    typeof value.profileFile !== "string"
  ) {
    return null;
  }
  const fields = value.fields.map(field);
  if (fields.some((entry) => entry === null)) {
    return null;
  }
  return {
    model: value.model as ColourModelName,
    group: value.group,
    fields: fields as ModelFieldView[],
    profile: value.profile,
    profileFile: value.profileFile,
  };
}

/** The word of a field's value for a screen reader ("degrees", "percent", ""). */
export function unitWords(unit: string): string {
  return unit === "°" ? "degrees" : unit === "%" ? "percent" : "";
}

/** A field's `aria-valuetext`: "215 degrees", "40 percent", "211" (no trailing space), "Mixed". */
export function valueWords(field: Pick<ModelFieldView, "text" | "unit" | "mixed">): string {
  if (field.mixed) {
    return "Mixed";
  }
  const words = unitWords(field.unit);
  return words === "" ? field.text : `${field.text} ${words}`;
}

/** A field's value in its tooltip, written as the field shows it: "215°", "40 %", "211", "Mixed". */
export function shownValue(field: Pick<ModelFieldView, "text" | "unit" | "mixed">): string {
  if (field.mixed) {
    return "Mixed";
  }
  return field.unit === "" ? field.text : `${field.text}${field.unit === "°" ? "" : " "}${field.unit}`;
}

/** The profile line of the CMYK row: the name, or "No profile". */
export function profileLine(view: Pick<ModelView, "profile">): string {
  return view.profile ?? "No profile";
}

/** The profile line's tooltip: the full name and the file name, `""` for no profile. */
export function profileTip(view: Pick<ModelView, "profile" | "profileFile">): string {
  if (view.profile === null) {
    return "";
  }
  return view.profileFile !== "" && view.profileFile !== view.profile ? `${view.profile}\n${view.profileFile}` : view.profile;
}

/** The value a drag at position `p` (0 to 1) on a field of `max` sets: a whole number. */
export function dragValue(p: number, max: number, grid: "normal" | "coarse" | "fine"): number {
  const raw = Math.min(1, Math.max(0, p)) * max;
  return grid === "coarse" ? Math.round(raw / 5) * 5 : Math.round(raw);
}

/** The steps of an arrow key: Shift (coarse) is 10, else 1. */
export function stepSize(steps: number, grid: "normal" | "coarse" | "fine"): number {
  return grid === "coarse" ? steps * 10 : steps;
}

/** The messages of a refused typed value. */
export const FIELD_MESSAGES = { number: "Enter a number", range: "Out of range" } as const;
