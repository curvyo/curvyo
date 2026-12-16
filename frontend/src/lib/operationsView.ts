/**
 * The one decoder of the Operations tab's JSON (`specs/0101-laser-operations` `adrs.md`
 * decision 6): `curvyo-editor-wasm/src/session/operations/view_json.rs` builds it, and every
 * field is checked here at runtime. No cast: a value of the wrong shape or with an enum text
 * this build does not know decodes to `null`, and the tab shows nothing rather than a guess. The
 * Rust contract test reads the same fixtures (`curvyo-editor-wasm/tests/fixtures/operations_view/`).
 */

import { asNumbersLines, type NumbersLine } from "./numbersLine.ts";
import { decodePicturesPart, type PicturesPart } from "./picturesView.ts";
import {
  asDisabled,
  asPathOptions,
  decodePick,
  decodeSettings,
  type DisabledPick,
  type OperationSettings,
  type PathOptionValues,
  type PickMaterial,
} from "./operationSettingsView.ts";

/** The node id as the session sends it: the JSON text is what the calls take back. */
export interface OperationId {
  peer: string;
  counter: number;
}

/** The kinds a row can have: the laser's six and the families' (ADR 0098 decision 3). */
export const OPERATION_KINDS = [
  "cut",
  "score",
  "engrave",
  "engrave_outline",
  "cut_out",
  "image",
  "draw",
  "perforate",
  "wavy",
  "deboss",
  "engrave_line",
  "foil",
  "running_stitch",
  "bean_stitch",
  "manual_stitch",
  "zigzag_stitch",
  "e_stitch",
  "ripple",
  "tatami_fill",
  "contour",
  "satin",
  "satin_column",
  "guided",
  "meander",
  "circular",
  "gradient",
  "pattern_stitch",
  "cross_stitch",
  "tartan",
  "lettering",
  "profile_outside",
  "profile_inside",
  "profile_on_line",
  "pocket",
  "drill",
  "v_carve",
  "face",
  "bore",
  "chamfer",
  "dogbone",
] as const;

/** The unfolded body of a plotter, embroidery or CNC row: the family's fields as the session
 * computes them (ADR 0098 decision 3); the laser has `settings` instead. */
export type FamilyBody =
  | { family: "plotter"; kind: string; fields: Record<string, unknown> }
  | { family: "embroidery"; kind: string; fields: Record<string, unknown> }
  | { family: "cnc"; kind: string; fields: Record<string, unknown>; tools: { id: string; name: string; line2: string }[] };

/** A row's kind; `unknown` for a kind this build does not know (criterion 26). */
export type OperationKind = (typeof OPERATION_KINDS)[number] | "unknown";

/** The two sections of the list with Cuts last on. */
export type OperationSection = "marking" | "cutting";

/** A row's tick over the selection: none, some (mixed) or all of it. */
export type TickState = "none" | "some" | "all";

/** A row that runs: its ring (the row's digit) and its time ("3 min 21 s"). */
export interface RowRun {
  digit: number;
  time: string;
}

/** One operation's row, in run order. */
export interface OperationRow {
  id: OperationId;
  name: string;
  kind: OperationKind;
  /** `null` for an unknown operation. */
  section: OperationSection | null;
  show: boolean;
  output: boolean;
  marginMm: number;
  items: number;
  tick: TickState;
  /** "Group 3" or "2 groups" while selected groups run in it in part; else `null`. */
  groupInPart: string | null;
  /** The row is the unfolded one (`specs/0111` criterion 17). */
  unfolded: boolean;
  /** The Settings block (`specs/0028`); `null` for a test grid row and an unknown operation. */
  settings: OperationSettings | null;
  /** The source line of a row a test grid made (`specs/0112` UX 6); `null` for any other row. */
  source: RowSource | null;
  /** The run ring and time of a row that runs (`specs/0029` UX 6.1); `null` for a row that does not. */
  run: RowRun | null;
  /** Line 3 (and line 4 of Engrave + Outline): the effective numbers; `null` for Unknown or damaged
   * settings. */
  numbers: NumbersLine[] | null;
  /** "Cut 1, run 3, 3 min 21 s" (the session's wording). */
  accessibleName: string;
  /** The session's line 2 of a CNC Face, Bore, Chamfer or Dogbone row ("Chamfer · Outside · 1 item"),
   * which holds the kind's detail; `null` on every other row. */
  line2: string | null;
  /** The Tabs row of the item part while selected items run in this unfolded Cut or Cut-out
   * (`specs/0139` criterion 5); `null` otherwise. */
  itemTabs: ItemTabs | null;
  /** The Path options, Start and Direction rows of the item part (`specs/0139` criteria 19 to
   * 21); `null` when `itemTabs` is. */
  itemPath: ItemPath | null;
  /** The Burns strip of the unfolded row (`specs/0166` criterion 4); `null` folded or without it. */
  burn: BurnRow | null;
  /** The item part's Burns rows (`specs/0166` criterion 5); `null` without a stroked selected item. */
  itemBurn: ItemBurn | null;
  /** The Pictures part of an unfolded Image row (`specs/cb8k` criterion 31); `null` otherwise. */
  pictures: PicturesPart | null;
  /** The thread of an embroidery row as "#RRGGBB"; `null` elsewhere. */
  thread: string | null;
  /** The unfolded body of a family row; `null` on a laser row. */
  body: FamilyBody | null;
}

/** What an operation burns of an item with a stroke (`specs/0166`). */
export type BurnValue = "path" | "stroke" | "both";

export const BURN_VALUES: readonly BurnValue[] = ["path", "stroke", "both"];

/** The Burns strip of an unfolded row (`specs/0166` `ux-notes.md` 2). */
export interface BurnRow {
  /** The picked value, `null` while unset. */
  value: BurnValue | null;
  /** The values the items get by the built-in default (the Default look). */
  defaults: BurnValue[];
}

/** The Burns rows of the item part (`specs/0166` `ux-notes.md` 3.2). */
export interface ItemBurn {
  /** Own pressed (`true`), Operation's (`false`), mixed (`null`). */
  own: boolean | null;
  /** The own value of every selected item when they agree. */
  value: BurnValue | null;
  /** The values the selected items burn by. */
  values: BurnValue[];
}

function asBurnValue(value: unknown): BurnValue | null {
  return (BURN_VALUES as readonly unknown[]).includes(value) ? (value as BurnValue) : null;
}

function asBurnValues(value: unknown): BurnValue[] | undefined {
  if (!Array.isArray(value)) return undefined;
  const out = value.map(asBurnValue);
  return out.every((v): v is BurnValue => v !== null) ? out : undefined;
}

function asBurnRow(value: unknown): BurnRow | null | undefined {
  if (value === null || value === undefined) return null;
  if (!isObject(value)) return undefined;
  const defaults = asBurnValues(value.defaults);
  const picked = value.value === null ? null : asBurnValue(value.value);
  if (defaults === undefined || (value.value !== null && picked === null)) return undefined;
  return { value: picked, defaults };
}

function asItemBurn(value: unknown): ItemBurn | null | undefined {
  if (value === null || value === undefined) return null;
  if (!isObject(value)) return undefined;
  const values = asBurnValues(value.values);
  const own = value.own === null ? null : typeof value.own === "boolean" ? value.own : undefined;
  const picked = value.value === null ? null : asBurnValue(value.value);
  if (values === undefined || own === undefined || (value.value !== null && picked === null)) return undefined;
  return { own, value: picked, values };
}

/** The path rows of the item part (`specs/0139` `ux-notes.md` 3.2 rows 2 to 4). */
export interface ItemPath {
  /** The Path options pill, only with a selected closed outline. */
  options: { own: boolean | null; summary: string | null; values: PathOptionValues | null } | null;
  /** The Start row, only with a selected closed outline. */
  start: { readout: string; set: boolean } | null;
  /** The Direction pick, only with a selected open outline; `value` `null` when mixed. */
  direction: { value: Direction | null } | null;
}

/** An open path's direction. */
export type Direction = "automatic" | "as_drawn" | "reversed";

function asItemPath(value: unknown): ItemPath | null | undefined {
  if (value === null || value === undefined) return null;
  if (!isObject(value)) return undefined;
  let options: ItemPath["options"] = null;
  if (value.options !== null && value.options !== undefined) {
    const o = value.options;
    if (!isObject(o)) return undefined;
    if (o.own !== null && typeof o.own !== "boolean") return undefined;
    if (o.summary !== null && typeof o.summary !== "string") return undefined;
    const values = asPathOptions(o.values);
    if (values === undefined) return undefined;
    options = { own: o.own as boolean | null, summary: o.summary as string | null, values };
  }
  let start: ItemPath["start"] = null;
  if (value.start !== null && value.start !== undefined) {
    const t = value.start;
    if (!isObject(t) || typeof t.readout !== "string" || typeof t.set !== "boolean") return undefined;
    start = { readout: t.readout, set: t.set };
  }
  let direction: ItemPath["direction"] = null;
  if (value.direction !== null && value.direction !== undefined) {
    const d = value.direction;
    if (!isObject(d)) return undefined;
    const v = d.value;
    if (v !== null && v !== "automatic" && v !== "as_drawn" && v !== "reversed") return undefined;
    direction = { value: v as Direction | null };
  }
  return { options, start, direction };
}

/** The Tabs row of the item part: Own pressed, Operation's, or mixed (`null`). */
export interface ItemTabs {
  own: boolean | null;
  /** "4 tabs", "Own tabs (3)", "Own tabs on some items". */
  readout: string;
}

/** The width chip of the current tab handle (`specs/0139` criterion 6). */
export interface TabChip {
  widthMm: number;
  ownWidth: boolean;
}

function asItemTabs(value: unknown): ItemTabs | null | undefined {
  if (value === null || value === undefined) return null;
  if (!isObject(value) || typeof value.readout !== "string") return undefined;
  if (value.own !== null && typeof value.own !== "boolean") return undefined;
  return { own: value.own as boolean | null, readout: value.readout };
}

function asTabChip(value: unknown): TabChip | null | undefined {
  if (value === null || value === undefined) return null;
  if (!isObject(value) || typeof value.width_mm !== "number" || typeof value.own_width !== "boolean") return undefined;
  return { widthMm: value.width_mm, ownWidth: value.own_width };
}

/** Which grid and cell a derived row runs: "Birch 3 mm · K7Q2M column 3, row 2". */
export interface RowSource {
  grid: OperationId;
  /** A cell row has no material pick (G10); the label row has the ordinary one. */
  cell: boolean;
  text: string;
}

/** One Select-bar kind button: the kind and what a press does (`specs/0111` criterion 2). */
export interface KindButton {
  kind: Exclude<OperationKind, "unknown">;
  /** "Assigns to Engrave 1" or "Creates Cut 1": the accessible description, never the name. */
  description: string;
  /** The button sits in the Operation group's second row, opened by its expander (`specs/0160`
   * criterion 55, `ux-notes.md` 20.2). */
  secondRow: boolean;
}

/** The read-only entered group's crumb (`specs/0111` criterion 11): the page, then the groups. */
export interface EnteredGroup {
  page: string;
  /** The entered groups' names, outermost first. */
  groups: string[];
}

/** What the pick "Material for all operations" shows: one material, Mixed, or Own numbers. */
export interface AllMaterial {
  /** The one material (the page's default while no operation exists); `null` for Own numbers and Mixed. */
  id: string | null;
  name: string | null;
  mixed: boolean;
  /** The materials no operation of the page can take, with the words that replace the symbols. */
  disabled: DisabledPick[];
}

/** The whole Operations tab of the active laser page. */
export interface OperationsView {
  /** The Cuts last switch; `null` where the family has none (embroidery, CNC). */
  cutsLast: boolean | null;
  rows: OperationRow[];
  /** Whether the page's Operations view toggle is pressed (`specs/0111` criterion 15). */
  operationsView: boolean;
  /** The five kind buttons in bar order; `null` while the Select bar hides them. */
  selectBarKinds: KindButton[] | null;
  /** The read-only entered group; `null` at the root. */
  enteredGroup: EnteredGroup | null;
  /** The materials of this machine the Material pick lists. */
  pick: PickMaterial[];
  /** The pick "Material for all operations" (`specs/0150` criteria 30, 33); `null` on a family page. */
  allMaterial: AllMaterial | null;
  /** The Tabs toggle of the Select bar (`specs/0139` UX 4.2): `null` while hidden, else on. */
  tabsTool: boolean | null;
  /** The width chip of the current tab handle; `null` without one. */
  tabChip: TabChip | null;
  /** On a CNC page, the Profile whose selected items have own tabs (`specs/0161` criterion 51). */
  tabsBack: OperationId | null;
}

type Json = Record<string, unknown>;

function isObject(value: unknown): value is Json {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function asId(value: unknown): OperationId | null {
  if (!isObject(value)) return null;
  if (typeof value.peer !== "string") return null;
  if (!Number.isSafeInteger(value.counter) || (value.counter as number) < 0) return null;
  return { peer: value.peer, counter: value.counter as number };
}

/** The node id a call sends back: the JSON text the session's bridge reads. */
export function operationIdText(id: OperationId): string {
  return JSON.stringify({ peer: id.peer, counter: id.counter });
}

/** A node id from the JSON text a call returns; `null` for anything else. */
export function decodeOperationId(text: string): OperationId | null {
  try {
    return asId(JSON.parse(text));
  } catch {
    return null;
  }
}

/** The id as one string, for comparisons and React keys. */
export function operationIdKey(id: OperationId): string {
  return `${id.peer}:${id.counter}`;
}

function asCount(value: unknown): number | null {
  return Number.isSafeInteger(value) && (value as number) >= 0 ? (value as number) : null;
}

/** A kind this build knows, else `unknown` (criterion 26, adrs.md decision 6: a kind string outside the contract is never a failed decode, as in Rust). */
function asKind(value: unknown): OperationKind {
  return typeof value === "string" && (OPERATION_KINDS as readonly string[]).includes(value)
    ? (value as OperationKind)
    : "unknown";
}

function asSection(value: unknown): OperationSection | null | undefined {
  if (value === null) return null;
  if (value === "marking" || value === "cutting") return value;
  return undefined;
}


function asTick(value: unknown): TickState | null {
  return value === "none" || value === "some" || value === "all" ? value : null;
}

function asSource(value: unknown): RowSource | null | undefined {
  if (value === null) return null;
  if (!isObject(value)) return undefined;
  const grid = asId(value.grid);
  if (grid === null || typeof value.cell !== "boolean" || typeof value.text !== "string") return undefined;
  return { grid, cell: value.cell, text: value.text };
}

function asRowRun(value: unknown): RowRun | null | undefined {
  if (value === null) return null;
  if (!isObject(value)) return undefined;
  const digit = asCount(value.digit);
  if (digit === null || typeof value.time !== "string") return undefined;
  return { digit, time: value.time };
}

function asRow(value: unknown): OperationRow | null {
  if (!isObject(value)) return null;
  const id = asId(value.id);
  const kind = asKind(value.kind);
  const section = asSection(value.section);
  const items = asCount(value.items);
  const tick = asTick(value.tick);
  const settings = decodeSettings(value.settings);
  const source = asSource(value.source);
  const run = asRowRun(value.run);
  const numbers = value.numbers === null ? null : (asNumbersLines(value.numbers) ?? undefined);
  const groupInPart = value.group_in_part === null ? null : typeof value.group_in_part === "string" ? value.group_in_part : undefined;
  const itemTabs = asItemTabs(value.item_tabs);
  const itemPath = asItemPath(value.item_path);
  const burn = asBurnRow(value.burn);
  const itemBurn = asItemBurn(value.item_burn);
  const pictures = decodePicturesPart(value.pictures);
  if (
    pictures === undefined ||
    itemTabs === undefined ||
    itemPath === undefined ||
    burn === undefined ||
    itemBurn === undefined ||
    groupInPart === undefined ||
    run === undefined ||
    numbers === undefined ||
    typeof value.accessible_name !== "string" ||
    typeof value.unfolded !== "boolean" ||
    settings === undefined ||
    source === undefined ||
    id === null ||
    typeof value.name !== "string" ||
    section === undefined ||
    typeof value.show !== "boolean" ||
    typeof value.output !== "boolean" ||
    typeof value.margin_mm !== "number" ||
    !Number.isFinite(value.margin_mm) ||
    value.margin_mm < 0 ||
    items === null ||
    tick === null
  ) {
    return null;
  }
  const thread = typeof value.thread === "string" ? value.thread : null;
  const line2 = typeof value.line2 === "string" ? value.line2 : null;
  const body = asBody(value.body);
  // An unknown operation has no section (criterion 26); a known laser one has one.
  const known = kind !== "unknown";
  if (known && section === null && body === null && !FAMILY_KINDS.includes(kind)) return null;
  return {
    id,
    name: value.name,
    kind,
    section: known ? section : null,
    show: value.show,
    output: value.output,
    marginMm: value.margin_mm,
    items,
    tick,
    groupInPart,
    unfolded: value.unfolded,
    settings,
    source,
    run,
    numbers,
    accessibleName: value.accessible_name,
    line2,
    itemTabs,
    itemPath,
    burn,
    itemBurn,
    pictures,
    thread,
    body,
  };
}

/** The kinds only the other families have; their rows carry no section. */
const FAMILY_KINDS: readonly OperationKind[] = ["draw", "perforate", "wavy", "deboss", "engrave_line", "foil", "score", "running_stitch", "bean_stitch", "manual_stitch", "zigzag_stitch", "e_stitch", "ripple", "tatami_fill", "contour", "satin", "satin_column", "guided", "meander", "circular", "gradient", "pattern_stitch", "cross_stitch", "tartan", "lettering", "profile_outside", "profile_inside", "profile_on_line", "pocket", "drill", "v_carve", "face", "bore", "chamfer", "dogbone", "cut"];

function asBody(value: unknown): FamilyBody | null {
  if (!isObject(value) || !isObject(value.fields)) return null;
  if (value.family === "plotter" || value.family === "embroidery") {
    return { family: value.family, kind: typeof value.kind === "string" ? value.kind : "", fields: value.fields };
  }
  if (value.family === "cnc" && Array.isArray(value.tools)) {
    const tools = value.tools.filter(isObject).map((t) => ({
      id: String(t.id ?? ""),
      name: String(t.name ?? ""),
      line2: String(t.line2 ?? ""),
    }));
    return { family: "cnc", kind: typeof value.kind === "string" ? value.kind : "", fields: value.fields, tools };
  }
  return null;
}

const BUTTON_KINDS = OPERATION_KINDS;

function asKindButtons(value: unknown): KindButton[] | null | undefined {
  if (value === null) return null;
  if (!Array.isArray(value)) return undefined;
  const buttons: KindButton[] = [];
  for (const raw of value) {
    if (!isObject(raw) || typeof raw.description !== "string") return undefined;
    const kind = (BUTTON_KINDS as readonly unknown[]).includes(raw.kind) ? (raw.kind as KindButton["kind"]) : null;
    if (kind === null) return undefined;
    buttons.push({ kind, description: raw.description, secondRow: raw.second_row === true });
  }
  return buttons;
}

function asEnteredGroup(value: unknown): EnteredGroup | null | undefined {
  if (value === null) return null;
  if (!isObject(value) || typeof value.page !== "string" || !Array.isArray(value.groups)) return undefined;
  if (value.groups.length === 0 || !value.groups.every((name) => typeof name === "string")) return undefined;
  return { page: value.page, groups: value.groups as string[] };
}

/** The "Material for all operations" part of the view; `null` when absent, `undefined` when wrong. */
function asAllMaterial(value: unknown): AllMaterial | null | undefined {
  if (value === null || value === undefined) return null;
  if (!isObject(value) || typeof value.mixed !== "boolean" || !Array.isArray(value.disabled)) return undefined;
  const id = value.id === null ? null : typeof value.id === "string" ? value.id : undefined;
  const name = value.name === null ? null : typeof value.name === "string" ? value.name : undefined;
  if (id === undefined || name === undefined) return undefined;
  const disabled: DisabledPick[] = [];
  for (const raw of value.disabled) {
    const entry = asDisabled(raw);
    if (entry === null) return undefined;
    disabled.push(entry);
  }
  return { id, name, mixed: value.mixed, disabled };
}

/**
 * The view in `value` (already parsed JSON), or `null`: `null` itself (a page that is not an
 * active laser page with its extension on), or any value that is not the view.
 */
export function decodeOperationsView(value: unknown): OperationsView | null {
  if (!isObject(value) || (typeof value.cuts_last !== "boolean" && value.cuts_last !== null) || !Array.isArray(value.rows)) {
    return null;
  }
  const rows: OperationRow[] = [];
  for (const raw of value.rows) {
    const row = asRow(raw);
    if (row === null) return null;
    rows.push(row);
  }
  const pick = decodePick(value.pick);
  const allMaterial = asAllMaterial(value.all_material);
  const selectBarKinds = asKindButtons(value.select_bar_kinds);
  const enteredGroup = asEnteredGroup(value.entered_group);
  const tabChip = asTabChip(value.tab_chip);
  const tabsTool = value.tabs_tool === null || value.tabs_tool === undefined ? null : value.tabs_tool;
  const tabsBack = value.tabs_back === null || value.tabs_back === undefined ? null : asId(value.tabs_back);
  if (
    tabChip === undefined ||
    (tabsTool !== null && typeof tabsTool !== "boolean") ||
    pick === null ||
    allMaterial === undefined ||
    typeof value.operations_view !== "boolean" ||
    selectBarKinds === undefined ||
    enteredGroup === undefined
  ) {
    return null;
  }
  return {
    cutsLast: value.cuts_last as boolean | null,
    rows,
    operationsView: value.operations_view,
    selectBarKinds,
    enteredGroup,
    pick,
    allMaterial,
    tabsTool: tabsTool as boolean | null,
    tabChip,
    tabsBack,
  };
}

/** The view a session's JSON text holds; `null` for bad JSON or a page without operations. */
export function decodeOperationsText(text: string): OperationsView | null {
  try {
    return decodeOperationsView(JSON.parse(text));
  } catch {
    return null;
  }
}
