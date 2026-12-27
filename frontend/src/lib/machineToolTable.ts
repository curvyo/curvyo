// The machine's tool table on the page (`specs/cac8` slice 4, `ux-notes.md` 11): what the watcher
// heard goes to the session once per change, what the session wants stored goes to the host, and
// the Tools tab's view as the session words it. The rules live in the session
// (`curvyo-editor-wasm` `machines/tool_table`); this only carries and decodes.
import type { LinkEntry } from "@/lib/connectorLink";
import type { ConfigWrite } from "@/lib/machineConfigLink";
import type { MachineTab } from "@/lib/machinePaneStore";

/** The session calls this wiring makes. */
export interface ToolTableSession {
  machine_tool_table_take(id: string, answer: string, owner: boolean, connector: string, nowMs: number): boolean;
  machine_tool_table_lost(id: string, nowMs: number): void;
  machine_tool_table_outgoing_json(): string;
  machine_tool_table_answer(id: string, answer: string, nowMs: number): void;
}

/** What was last given to the session per machine, so a change is given once. */
export type GivenTables = Map<string, unknown>;

/** Gives the session every machine's changed table word; `true` when a copy changed. */
export function takeTables(
  session: ToolTableSession,
  ids: readonly string[],
  entryOf: (id: string) => LinkEntry,
  given: GivenTables,
  nowMs: number,
): boolean {
  let changed = false;
  for (const id of ids) {
    const entry = entryOf(id);
    const word = entry.toolTable;
    if (given.get(id) === word) continue;
    given.set(id, word);
    if (word === null || word === undefined) {
      session.machine_tool_table_lost(id, nowMs);
      changed = true;
      continue;
    }
    // The role is known from the first status of the connection (as for the config).
    const role = entry.session?.role;
    if (role === undefined) {
      given.delete(id);
      continue;
    }
    const answer = word === "unsupported" ? "unsupported" : JSON.stringify(word);
    changed = session.machine_tool_table_take(id, answer, role === "Owner", entry.paired?.connectorName ?? "", nowMs) || changed;
  }
  return changed;
}

interface Outgoing {
  profileId: string;
  table: unknown;
  base: string | null;
}

/** Sends the edit that waits, once, and gives the connector's answer to the session. */
export async function flushToolTableWrite(
  session: ToolTableSession,
  addressOf: (id: string) => string,
  invoke: <T>(command: string, args: Record<string, unknown>) => Promise<T>,
  sync: () => void,
): Promise<void> {
  const text = session.machine_tool_table_outgoing_json();
  if (text === "") return;
  const out = JSON.parse(text) as Outgoing;
  let answer: unknown;
  try {
    answer = await invoke("connector_tool_table_command", {
      profileId: out.profileId,
      address: addressOf(out.profileId),
      table: out.table,
      base: out.base,
    });
  } catch {
    answer = { kind: "failed", error: { kind: "other", message: "Connection lost" } };
  }
  session.machine_tool_table_answer(out.profileId, JSON.stringify(answer), Date.now());
  sync();
  // An edit that waited behind this write goes out at once after its answer.
  void flushToolTableWrite(session, addressOf, invoke, sync);
}

/** A library tool the add list offers (`ux-notes.md` 11.6). */
export interface AddTool {
  id: string;
  name: string;
  /** The line under the name: the tool's, or "In the table as T7" for a tool already in the table. */
  line: string;
  kind: "flat" | "ball" | "v_bit" | "drill";
  /** The number the tool already has in the table, `null` when it is not in it. */
  inTable: number | null;
}

/** One pocket of a row's list (`ux-notes.md` 11.5): `holds` this row's number, `free` holds no
 * row's, `taken` holds another row's (listed, unavailable). */
export interface PocketChoice {
  index: number;
  label: string;
  state: "holds" | "free" | "taken";
  line: string | null;
}

/** One row of the table. */
export interface ToolRow {
  number: number;
  name: string;
  /** The row's second line, in the session's words (`ux-notes.md` 11.3). */
  line2: string;
  /** "Library tool: Flat 3 mm" or "Not in your library"; `null` for a blank row. */
  linkLine: string | null;
  /** "Length 38 mm" of a row that has a length, else `null`. */
  lengthLine: string | null;
  /** The row's second line as a screen reader says it. */
  description: string;
  /** The lines of a read-only row's cutting values: only what is set. */
  plainValues: string[];
  /** The tool the row links to: the identity a row keeps its component by when it is renumbered. */
  toolId: string | null;
  /** "Pocket 3" or "No pocket"; `null` when the machine's config has no changer. */
  pocketLabel: string | null;
  pockets: PocketChoice[];
  length: number | null;
  feed: number | null;
  plunge: number | null;
  spindle: number | null;
  stepDown: number | null;
  /** The doubtful marks by field key (`feed_mm_min`, `plunge_mm_min`, `spindle_rpm`). */
  doubts: Record<string, string>;
}

/** The last write of the table as the session words it. */
export interface ToolWrite {
  op: "set" | "add" | "delete";
  key: string;
  state: "writing" | "invalid" | "changed" | "lost";
  text: string | null;
  /** The tab's failure line; `null` where the field or nothing tells it. */
  line: string | null;
  /** The row and field a refusal names, when they are on screen. */
  target: { number: number; field: string } | null;
  atMs: number;
}

/** The Tools tab of a machine (`machine_tool_table_view_json`). */
export interface ToolsView {
  state: "older" | "newer" | "member" | "owner" | "offline";
  line: string | null;
  /** The tab's failure line (the newer of the table's last write and the pocket pick's), `null` when none stands. */
  failure: string | null;
  /** The pocket pick is on its way. */
  pocketBusy: boolean;
  connector: string;
  editable: boolean;
  count: number;
  /** The count at the bar's right: "workshop-pi · 3". */
  countLine: string;
  hasChanger: boolean;
  rows: ToolRow[];
  add: { greyed: string | null; library: AddTool[]; blank: { name: string; line: string } } | null;
  write: ToolWrite | null;
}

/** The tab's view, `null` where the tab is absent or the text does not read. */
export function decodeToolsView(text: string | undefined): ToolsView | null {
  if (!text) return null;
  try {
    const value: unknown = JSON.parse(text);
    if (value === null || typeof value !== "object" || !Array.isArray((value as ToolsView).rows)) return null;
    return value as ToolsView;
  } catch {
    return null;
  }
}

/** The tab's own write in the shape of the config's, so the one alert hook serves both. */
export function asConfigWrite(write: ToolWrite): ConfigWrite {
  return { key: write.key, state: write.state, text: write.text ?? undefined, at_ms: write.atMs };
}

/** The write that concerns the field `field` of row `number`: it waits, was refused there or
 * another owner was first; `null` for any other field. */
export function fieldWrite(view: ToolsView, number: number, field: string): ToolWrite | null {
  const write = view.write;
  if (write === null || write.op !== "set") return null;
  // A refusal that names no row field shows in the failure line only (`ux-notes.md` 11.8).
  if (write.key === `${number}.${field}`) return write.state === "invalid" && write.line !== null ? null : write;
  return write.target !== null && write.target.number === number && write.target.field === field ? write : null;
}

/** Whether a press of "+ Tool" or a trash waits for its answer. */
export function isWriting(view: ToolsView, op: "add" | "delete", key?: string): boolean {
  const write = view.write;
  return write !== null && write.state === "writing" && write.op === op && (key === undefined || write.key === key);
}

/** The number a focus goes to after the row `number` was deleted: the next row's, else the
 * previous row's, else `null` for "+ Tool" (`ux-notes.md` 11.9). */
export function focusAfterDelete(rows: readonly ToolRow[], number: number): number | null {
  const at = rows.findIndex((r) => r.number === number);
  if (at < 0) return null;
  return (rows[at + 1] ?? rows[at - 1])?.number ?? null;
}

/** The tabs the strip shows, in order (`ux-notes.md` 11.1): an owner Set up, Jog, Settings and
 * Tools; a member Settings and Tools; a tab that is absent is not in the list. */
export function stripTabs(setup: boolean, jog: boolean, tools: boolean): MachineTab[] {
  const tabs: MachineTab[] = [];
  if (setup) tabs.push("setup");
  if (setup && jog) tabs.push("jog");
  tabs.push("settings");
  if (tools) tabs.push("tools");
  return tabs;
}

/** The tab shown: the asked one when the strip has it, else Settings (a remembered `tools` or
 * `jog` falls back where the tab is absent). */
export function shownTab(asked: MachineTab, tabs: readonly MachineTab[]): MachineTab {
  return tabs.includes(asked) ? asked : "settings";
}

/** A row of an inline pick list, as `InlinePickList` takes it (the fields used here). */
export interface ListRow {
  id: string;
  name: string;
  detail: string;
  status?: string;
  disabled?: boolean;
  selected?: boolean;
  group?: string;
}

/** The pocket list of a row (`ux-notes.md` 11.5), in pocket order: the pocket that holds the
 * row's number is selected, a free one says what it holds, one another row uses is listed
 * unavailable with that row. There is no "None" row. */
export function pocketRows(row: ToolRow): ListRow[] {
  return row.pockets.map((p) => ({
    id: String(p.index),
    name: p.label,
    detail: "",
    selected: p.state === "holds",
    disabled: p.state === "taken",
    ...(p.line === null ? {} : { status: p.line }),
  }));
}

/** The add list (`ux-notes.md` 11.6): "From library" in the library's order, a tool already in
 * the table unavailable with "In the table as T7", then "Blank" with its one row. */
export function addRows(tools: readonly AddTool[], blank: { name: string; line: string }): ListRow[] {
  return [
    ...tools.map((t) => ({
      id: `lib:${t.id}`,
      name: t.name,
      detail: "",
      status: t.line,
      disabled: t.inTable !== null,
      group: "From library",
    })),
    { id: BLANK, name: blank.name, detail: "", status: blank.line, group: "Blank" },
  ];
}

/** The id of the blank row of the add list. */
export const BLANK = "blank";

/** The edit an add-list pick makes. */
export function addCommand(id: string): { op: "add"; toolId: string | null } {
  return { op: "add", toolId: id === BLANK ? null : id.slice("lib:".length) };
}

/** The key each row keeps while it is on screen, with the tool each key was made for. */
export interface RowKeys {
  keys: Map<number, string>;
  toolIds: Map<number, string | null>;
  counter: number;
}

/** The key each row keeps while it is on screen, by its number: a push that moves a row (another
 * owner deleted one above it) keeps its component, so a field being typed in is not unmounted.
 * A row the maker renumbered (`rename`) keeps the key of its old number; so does a library row
 * another owner renumbered (a number that left, with the same tool); a new number gets a new one. */
export function nextRowKeys(
  prev: RowKeys,
  rows: readonly Pick<ToolRow, "number" | "toolId">[],
  rename: { from: number; to: number } | null,
): RowKeys {
  const numbers = rows.map((r) => r.number);
  const keys = new Map<number, string>();
  const toolIds = new Map<number, string | null>();
  const used = new Set<string>();
  let counter = prev.counter;
  const left = [...prev.keys.keys()].filter((n) => !numbers.includes(n));
  for (const { number: n, toolId } of rows) {
    let key = prev.keys.get(n);
    if (key === undefined && rename !== null && rename.to === n && !numbers.includes(rename.from)) key = prev.keys.get(rename.from);
    if (key === undefined && toolId !== null) {
      const from = left.find((o) => prev.toolIds.get(o) === toolId && !used.has(prev.keys.get(o) ?? ""));
      if (from !== undefined) key = prev.keys.get(from);
    }
    if (key === undefined) key = `row-${counter++}`;
    used.add(key);
    keys.set(n, key);
    toolIds.set(n, toolId);
  }
  return { keys, toolIds, counter };
}

/** The fields of an unfolded row (`ux-notes.md` 11.4): the session's key, the accessible name,
 * the visible prefix, the unit and the committed text. */
export function rowFields(row: ToolRow): { key: string; label: string; prefix: string; unit: string; shown: string }[] {
  const text = (v: number | null) => (v === null ? "" : String(v));
  return [
    { key: "feed_mm_min", label: "Feed, mm/min", prefix: "Feed", unit: "mm/min", shown: text(row.feed) },
    { key: "plunge_mm_min", label: "Plunge, mm/min", prefix: "Plunge", unit: "mm/min", shown: text(row.plunge) },
    { key: "spindle_rpm", label: "Spindle, rpm", prefix: "Spindle", unit: "rpm", shown: text(row.spindle) },
    { key: "step_down_mm", label: "Step-down, mm", prefix: "Step-down", unit: "mm", shown: text(row.stepDown) },
  ];
}
