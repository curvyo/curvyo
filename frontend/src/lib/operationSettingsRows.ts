/**
 * The texts and rules of the Settings block (`specs/0028-material-test-library` `ux-notes.md`
 * section 8): the head, the Material pick's value, the state lines, the number fields' names and
 * the "Material 60" lines beside typed numbers. Pure functions over the decoded view
 * (`operationSettingsView.ts`); the component draws what these return.
 */
import type {
  FieldNumbers,
  OperationSettings,
  PickMaterial,
  SetKind,
  SettingsField,
  SettingsRole,
  SetView,
} from "./operationSettingsView.ts";
import type { PickKind } from "./picks.ts";

/** The set kind word of a material kind. */
export const SET_WORDS: Record<SetKind, string> = { cut: "Cut", score: "Score", engrave: "Engrave", image: "Image" };

/** With more than this many materials the pick shows a Filter field (Proposal). */
export const PICK_FILTER_ABOVE = 8;

/** The three number fields of a set, in the order they are drawn. */
export const FIELDS: readonly { field: SettingsField; label: string; unit: string; unitWords: string }[] = [
  { field: "power", label: "Power", unit: "%", unitWords: "percent" },
  { field: "speed", label: "Speed", unit: "mm/min", unitWords: "millimetres per minute" },
  { field: "passes", label: "Passes", unit: "×", unitWords: "passes" },
];

/** A number as a field shows it: no trailing zeros, "" for a number that is not there. */
export function numberText(value: number | null): string {
  return value === null ? "" : String(value);
}

/** The value of `field` in `numbers`. */
export function fieldOf(numbers: FieldNumbers, field: SettingsField): number {
  switch (field) {
    case "power":
      return numbers.powerPct;
    case "speed":
      return numbers.speedMmMin;
    case "passes":
      return numbers.passes;
  }
}

/** The material's number beside a typed field: "Material 60" (the unit is in the field). */
export function materialLine(set: SetView, field: SettingsField): string | null {
  if (!set.typed.includes(field) || set.material === null) return null;
  return `Material ${fieldOf(set.material, field)}`;
}

/** The field's description for assistive technology: "Material 60 %". */
export function materialDescription(set: SetView, field: SettingsField): string | null {
  const line = materialLine(set, field);
  if (line === null) return null;
  const unit = FIELDS.find((entry) => entry.field === field)?.unit ?? "";
  return `${line} ${unit}`.trim();
}

/** The accessible name of a field: "Power, percent"; the Outline set of Engrave + Outline says so. */
export function fieldName(field: SettingsField, role: SettingsRole, twoSets: boolean): string {
  const entry = FIELDS.find((candidate) => candidate.field === field);
  const base = `${entry?.label ?? field}, ${entry?.unitWords ?? ""}`;
  return twoSets ? `${base}, ${role === "outline" ? "outline" : "hatch"}` : base;
}

/** The symbol of a state line. */
export type StateGlyph = "not-found" | "differs" | "warning";

/** One state line of the block: a glyph and a text (at most two, `ux-notes.md` 8.1). */
export interface StateLine {
  glyph: StateGlyph;
  text: string;
}

/** The lines of states (b), (c) and "Differs", then the speed warning, then the effective feed
 * (`specs/0174` LQ8), which is the line dropped when two are shown already. */
export function stateLines(settings: OperationSettings): StateLine[] {
  const lines: StateLine[] = [];
  if (settings.reason !== null) lines.push({ glyph: "not-found", text: settings.reason });
  if (settings.differs !== null) lines.push({ glyph: "differs", text: settings.differs });
  if (settings.overFeed !== null) lines.push({ glyph: "warning", text: settings.overFeed });
  if (settings.effectiveFeed !== null && lines.length < 2) lines.push({ glyph: "warning", text: settings.effectiveFeed });
  return lines;
}

/** The block's accessible summary: "Power 65 %, speed 3000 mm/min, 1 pass, from Birch 3 mm, differs". */
export function blockSummary(settings: OperationSettings): string {
  const main = settings.sets.find((set) => set.role === "main");
  if (settings.state === "damaged") return "Damaged settings";
  if (!main) return "Damaged settings";
  const { powerPct, speedMmMin, passes } = main.run;
  const parts = [`Power ${powerPct} %`, `speed ${speedMmMin} mm/min`, `${passes} ${passes === 1 ? "pass" : "passes"}`];
  if (settings.material !== null) parts.push(`from ${settings.material.name}`);
  if (settings.differs !== null) parts.push("differs");
  if (settings.effectiveFeed !== null) parts.push(effectiveFeedWords(settings.effectiveFeed));
  return parts.join(", ");
}

/** The effective-feed line as a part of the summary: "effective feed about 12200 mm/min". */
function effectiveFeedWords(line: string): string {
  const words = line.endsWith(".") ? line.slice(0, -1) : line;
  return words.charAt(0).toLowerCase() + words.slice(1);
}

/** The polite status after Reset to material. */
export function resetStatus(materialName: string): string {
  return `Numbers reset to ${materialName}.`;
}

/** The pick value of the source row: the material's name, "Own numbers", or "Mixed" when the rows differ. */
export function pickValue(rows: readonly { settings: OperationSettings | null }[]): { text: string; mixed: boolean } {
  const values = rows.map((row) => row.settings?.material?.name ?? null);
  const first = values[0] ?? null;
  const ids = rows.map((row) => row.settings?.material?.id ?? null);
  const same = ids.every((id) => id === (ids[0] ?? null));
  if (!same) return { text: "Mixed", mixed: true };
  return { text: first ?? "Own numbers", mixed: false };
}

/** The value of the "Material for all operations" pick (`specs/0150` criterion 33). */
export function allPickValue(all: { name: string | null; mixed: boolean }): { text: string; mixed: boolean } {
  return all.mixed ? { text: "Mixed", mixed: true } : { text: all.name ?? "Own numbers", mixed: false };
}

/** The head: the operation's name, or "3 operations". */
export function blockHead(names: readonly string[]): string {
  return names.length === 1 ? (names[0] ?? "") : `${names.length} operations`;
}

/** The pick entries that stay after the Filter text (by name, case-insensitive). */
export function filterPick(pick: readonly PickMaterial[], query: string): PickMaterial[] {
  const needle = query.trim().toLowerCase();
  return needle === "" ? [...pick] : pick.filter((entry) => entry.name.toLowerCase().includes(needle));
}

/** "3.0 mm": the thickness as the rows and the pick show it. */
export function thicknessText(mm: number): string {
  return `${Number.isInteger(mm) ? mm.toFixed(1) : String(mm)} mm`;
}

/** The kind symbols' words in a material's accessible name: "Cut and Engrave sets". */
export function kindsText(kinds: readonly SetKind[]): string {
  const words = kinds.map((kind) => SET_WORDS[kind]);
  if (words.length === 0) return "no sets";
  if (words.length === 1) return `${words[0]} set`;
  return `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]} sets`;
}

/** Whether "Edit material" shows: the material is readable (states a, c and "Differs" with them). */
export function canEditMaterial(settings: OperationSettings, pick: readonly PickMaterial[]): boolean {
  return settings.material !== null && pick.some((entry) => entry.id === settings.material?.id);
}

/** Whether a pick entry is disabled for the single selected operation, with its words. */
export function disabledReason(settings: OperationSettings | null, id: string): string | null {
  return settings?.disabled.find((entry) => entry.id === id)?.reason ?? null;
}

/**
 * The pick pick of the selected rows (`specs/0146` criteria 13, 15): the pressed pick (`null`
 * while the linked operations follow different ones) and whether each pick can be pressed (some
 * linked operation's material has its set). Rows without a link are not counted; `null` when no
 * row is linked, then no pick pick shows.
 */
export function pickChoices(
  rows: readonly { settings: OperationSettings | null }[],
): { value: PickKind | null; available: (kind: PickKind) => boolean } | null {
  const linked = rows.flatMap((row) => (row.settings !== null && row.settings.material !== null ? [row.settings] : []));
  if (linked.length === 0) return null;
  const first = linked[0]?.pick ?? "best";
  const same = linked.every((settings) => settings.pick === first);
  return {
    value: same ? first : null,
    available: (kind) => linked.some((settings) => settings.picks.find((choice) => choice.pick === kind)?.available === true),
  };
}
