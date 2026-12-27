// The Output row of a laser or mill operation (`specs/bkdk-canonical-machine-interface` S2b-C1,
// `ux-notes.md` 11.2 and 11.3): the session's row decoded, the pick's rows and the accessible
// names. The rules (which outputs, which refusal, what a pick writes) are the session's; this
// module only words them.

/** One output of the machine's config as the pick lists it. */
export interface OutputChoice {
  output: number;
  /** Its name, "Output 2" without one. */
  name: string;
  /** "Hook relay", "Pin 3", with ` · why a job would be refused` after it. */
  detail: string;
  analog: boolean;
}

/** The value slot beside the pick. */
export type OutputValue = { kind: "none" } | { kind: "on" } | { kind: "level"; pct: number };

/** The Output row of one operation. */
export interface OperationOutputRow {
  choices: OutputChoice[];
  /** The output the operation names, `null` for None. */
  selected: number | null;
  /** "Output: None", "Output: Relay", "Output: Output 2 · missing". */
  label: string;
  /** The config is held and lacks the stored output. */
  missing: boolean;
  /** The last, selected row for a stored output the choices lack, in the session's words. */
  stored: { name: string; detail: string } | null;
  value: OutputValue;
}

/** One row of the open list (the shape `InlinePickList` takes). */
export interface OutputPickRow {
  id: string;
  name: string;
  detail: string;
  selected?: boolean;
}

/** The id of the list's first row, which takes the stored output back. */
export const NONE_ID = "none";

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);
const whole = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value);

function asChoice(raw: unknown): OutputChoice | null {
  if (!isObject(raw) || !whole(raw.output) || typeof raw.name !== "string" || typeof raw.detail !== "string" || typeof raw.analog !== "boolean") return null;
  return { output: raw.output, name: raw.name, detail: raw.detail, analog: raw.analog };
}

function asValue(raw: unknown): OutputValue | null {
  if (!isObject(raw)) return null;
  if (raw.kind === "none" || raw.kind === "on") return { kind: raw.kind };
  if (raw.kind === "level" && whole(raw.pct)) return { kind: "level", pct: raw.pct };
  return null;
}

/** The row as the session sends it (`null` or absent: no row, the pick is not shown); `undefined`
 * for a value of the wrong shape. */
export function decodeOutputRow(raw: unknown): OperationOutputRow | null | undefined {
  if (raw === null || raw === undefined) return null;
  if (!isObject(raw) || !Array.isArray(raw.choices) || typeof raw.label !== "string" || typeof raw.missing !== "boolean") return undefined;
  const choices = raw.choices.map(asChoice);
  const value = asValue(raw.value);
  const selected = raw.selected === null ? null : whole(raw.selected) ? raw.selected : undefined;
  const stored = raw.stored === null || raw.stored === undefined ? null : isObject(raw.stored) && typeof raw.stored.name === "string" && typeof raw.stored.detail === "string" ? { name: raw.stored.name, detail: raw.stored.detail } : undefined;
  if (choices.some((c) => c === null) || value === null || selected === undefined || stored === undefined) return undefined;
  return { choices: choices as OutputChoice[], selected, label: raw.label, missing: raw.missing, stored, value };
}

/** The open list: None first, one row per output by number with its target as the detail, and, for
 * a stored output that is not among them, the session's last selected row, which stays until another is picked. */
export function pickRows(row: OperationOutputRow): OutputPickRow[] {
  const rows: OutputPickRow[] = [{ id: NONE_ID, name: "None", detail: "", selected: row.selected === null }];
  for (const c of row.choices) rows.push({ id: String(c.output), name: c.name, detail: c.detail, selected: row.selected === c.output });
  if (row.selected !== null && row.stored !== null) {
    rows.push({ id: String(row.selected), name: row.stored.name, detail: row.stored.detail, selected: true });
  }
  return rows;
}

/** The output a pick of row `id` names: 0 for None. */
export function outputOfPick(id: string): number {
  return id === NONE_ID ? 0 : Number(id);
}

/** The pick's accessible name: "Output: Relay, On", "Output: Air pump", "Output: Output 2, missing". */
export function pickName(row: OperationOutputRow): string {
  const base = row.label.replace(" · missing", "");
  if (row.missing) return `${base}, missing`;
  return row.value.kind === "on" ? `${base}, On` : base;
}

/** The analog level field's name: "Air pump level, percent". */
export function levelName(row: OperationOutputRow): string {
  const name = row.choices.find((c) => c.output === row.selected)?.name ?? row.stored?.name ?? "";
  return `${name} level, percent`;
}
