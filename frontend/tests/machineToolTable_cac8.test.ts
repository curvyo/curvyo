// `specs/cac8` slice 4 on the frontend: the Tools tab's wiring and words (UX notes section 11).

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { rememberedTab } from "../src/lib/machinePaneStore.ts";
import { openingTab } from "../src/lib/machineSetupView.ts";
import {
  addCommand,
  addRows,
  asConfigWrite,
  decodeToolsView,
  fieldWrite,
  flushToolTableWrite,
  focusAfterDelete,
  isWriting,
  nextRowKeys,
  pocketRows,
  shownTab,
  stripTabs,
  takeTables,
  type ToolRow,
  type ToolsView,
  type ToolWrite,
} from "../src/lib/machineToolTable.ts";

function row(patch: Partial<ToolRow> = {}): ToolRow {
  return {
    number: 7,
    name: "Flat 3 mm",
    line2: "Pocket 3 \u00b7 Length 38 mm",
    linkLine: "Library tool: Flat 3 mm",
    lengthLine: "Length 38 mm",
    description: "Pocket 3, Length 38 mm",
    plainValues: ["Feed 1,200 mm/min"],
    toolId: "flat-3",
    pocketLabel: "Pocket 3",
    pockets: [],
    length: 38,
    feed: 1200,
    plunge: 300,
    spindle: 18000,
    stepDown: 1,
    doubts: {},
    ...patch,
  };
}

function view(patch: Partial<ToolsView> = {}): ToolsView {
  return { state: "owner", line: null, failure: null, pocketBusy: false, connector: "workshop-pi", editable: true, count: 1, countLine: "workshop-pi \u00b7 1", hasChanger: true, rows: [row()], add: null, write: null, ...patch };
}

const write = (patch: Partial<ToolWrite>): ToolWrite => ({ op: "set", key: "7.feed_mm_min", state: "writing", text: null, line: null, target: null, atMs: 5, ...patch });

type Calls = string[];
function fakeSession(calls: Calls, outgoing: string[] = []) {
  return {
    machine_tool_table_take: (id: string, answer: string, owner: boolean, connector: string) => (calls.push(`take ${id} ${answer} ${owner} ${connector}`), true),
    machine_tool_table_lost: (id: string) => void calls.push(`lost ${id}`),
    machine_tool_table_outgoing_json: () => outgoing.shift() ?? "",
    machine_tool_table_answer: (id: string, answer: string) => void calls.push(`answer ${id} ${answer}`),
  };
}

const entry = (patch: object) => ({ toolTable: null, session: { role: "Owner" }, paired: { connectorName: "workshop-pi" }, ...patch }) as never;

test("C21 a table word goes to the session once, with the role and the connector's name", () => {
  const calls: Calls = [];
  const given = new Map<string, unknown>();
  const word = { type: "ToolTable", table: null, base: null };
  const e = entry({ toolTable: word });
  assert.equal(takeTables(fakeSession(calls), ["m"], () => e, given, 1), true);
  assert.equal(takeTables(fakeSession(calls), ["m"], () => e, given, 2), false);
  assert.deepEqual(calls, [`take m ${JSON.stringify(word)} true workshop-pi`]);
});

test("C21 an older connector and a lost connection reach the session as their own words", () => {
  const calls: Calls = [];
  const given = new Map<string, unknown>();
  takeTables(fakeSession(calls), ["m"], () => entry({ toolTable: "unsupported" }), given, 1);
  takeTables(fakeSession(calls), ["m"], () => entry({ toolTable: null }), given, 2);
  assert.deepEqual(calls, ["take m unsupported true workshop-pi", "lost m"]);
});

test("C23 a table waits for the role, which the first status brings", () => {
  const calls: Calls = [];
  const given = new Map<string, unknown>();
  const word = { type: "ToolTable", table: { format: 1, tools: [] }, base: "a" };
  takeTables(fakeSession(calls), ["m"], () => entry({ toolTable: word, session: undefined }), given, 1);
  assert.deepEqual(calls, []);
  takeTables(fakeSession(calls), ["m"], () => entry({ toolTable: word, session: { role: "Member" } }), given, 2);
  assert.match(calls[0], /true|false/);
  assert.ok(calls[0].endsWith("false workshop-pi"), "a member is not an owner");
});

test("C22 the waiting edit goes to the host once and its answer to the session; a failed call is a lost connection", async () => {
  const calls: Calls = [];
  const out = JSON.stringify({ profileId: "m", table: { format: 1, tools: [] }, base: null });
  const sent: unknown[] = [];
  const invoke = async <T,>(command: string, args: Record<string, unknown>): Promise<T> => {
    sent.push([command, args]);
    return { kind: "stored" } as T;
  };
  await flushToolTableWrite(fakeSession(calls, [out]), () => "workshop-pi:7000", invoke, () => calls.push("sync"));
  assert.deepEqual(sent, [["connector_tool_table_command", { profileId: "m", address: "workshop-pi:7000", table: { format: 1, tools: [] }, base: null }]]);
  assert.deepEqual(calls, [`answer m {"kind":"stored"}`, "sync"]);
  const lost: Calls = [];
  const failing = async <T,>(): Promise<T> => {
    throw new Error("down");
  };
  await flushToolTableWrite(fakeSession(lost, [out]), () => "", failing, () => {});
  assert.match(lost[0], /Connection lost/);
});

test("the tab's view decodes, and an absent tab or garbage is none", () => {
  assert.equal(decodeToolsView("null"), null);
  assert.equal(decodeToolsView(undefined), null);
  assert.equal(decodeToolsView("{"), null);
  assert.equal(decodeToolsView(JSON.stringify(view()))?.rows[0].name, "Flat 3 mm");
});

test("C38 strip: an owner has four tabs, a member two, and Tools is absent without a view (C41)", () => {
  assert.deepEqual(stripTabs(true, true, true), ["setup", "jog", "settings", "tools"]);
  assert.deepEqual(stripTabs(false, false, true), ["settings", "tools"], "a member gets the strip too");
  assert.deepEqual(stripTabs(false, false, false), ["settings"], "one tab draws no strip");
  assert.equal(shownTab("tools", ["setup", "settings"]), "settings", "a remembered tools falls back where it is absent");
  assert.equal(shownTab("tools", ["settings", "tools"]), "tools");
});

test("C38 a remembered Tools tab is read, and a member opens on it", () => {
  assert.equal(rememberedTab({ getItem: () => JSON.stringify({ tab: "tools" }) }), "tools");
  assert.equal(openingTab("tools", false, false), "tools");
  assert.equal(openingTab("tools", true, false), "tools");
  assert.equal(openingTab("setup", false, false), "settings");
});

test("C25 the pocket list marks the holder, offers a free pocket with what it holds, and lists a taken one unavailable", () => {
  const rows = pocketRows(
    row({
      pockets: [
        { index: 0, label: "Pocket 1", state: "taken", line: "T1 Flat 6 mm" },
        { index: 1, label: "Pocket 2", state: "free", line: "Holds T12" },
        { index: 2, label: "Pocket 3", state: "holds", line: null },
      ],
    }),
  );
  assert.deepEqual(rows.map((r) => [r.id, r.selected, r.disabled, r.status]), [
    ["0", false, true, "T1 Flat 6 mm"],
    ["1", false, false, "Holds T12"],
    ["2", true, false, undefined],
  ]);
});

test("C26 the add list: library tools in order, a tool in the table unavailable with its number, then Blank", () => {
  const rows = addRows([
    { id: "flat-3", name: "Flat 3 mm", line: "In the table as T7", kind: "flat", inTable: 7 },
    { id: "ball-2", name: "Ball 2 mm", line: "Ø 2 mm · 2 flutes", kind: "ball", inTable: null },
  ], { name: "Blank tool", line: "No library link" });
  assert.deepEqual(rows.map((r) => [r.id, r.group, r.disabled, r.status]), [
    ["lib:flat-3", "From library", true, "In the table as T7"],
    ["lib:ball-2", "From library", false, "Ø 2 mm · 2 flutes"],
    ["blank", "Blank", undefined, "No library link"],
  ]);
  assert.equal(rows[2].name, "Blank tool");
  assert.deepEqual(addCommand("lib:ball-2"), { op: "add", toolId: "ball-2" });
  assert.deepEqual(addCommand("blank"), { op: "add", toolId: null });
});

test("C22 the field of a write: the one it waits on, the one a refusal names, no other", () => {
  const v = view({ write: write({}) });
  assert.equal(fieldWrite(v, 7, "feed_mm_min")?.state, "writing");
  assert.equal(fieldWrite(v, 7, "plunge_mm_min"), null);
  assert.equal(fieldWrite(v, 8, "feed_mm_min"), null);
  const refused = view({ write: write({ key: "7.number", state: "invalid", text: "tools[1].number: 5 is used by tools[0]", target: { number: 7, field: "number" } }) });
  assert.equal(fieldWrite(refused, 7, "number")?.text, "tools[1].number: 5 is used by tools[0]");
  assert.equal(asConfigWrite(refused.write as ToolWrite).state, "invalid");
  assert.equal(fieldWrite(view({ write: write({ op: "add", key: "8" }) }), 7, "feed_mm_min"), null, "an add is not a field's write");
});

test("the focus after a delete goes to the next row, else the previous, else the Add button", () => {
  const rows = [row({ number: 1 }), row({ number: 2 }), row({ number: 3 })];
  assert.equal(focusAfterDelete(rows, 2), 3);
  assert.equal(focusAfterDelete(rows, 3), 2);
  assert.equal(focusAfterDelete([row({ number: 1 })], 1), null);
});

test("C41 the tab is not drawn in the browser build, and the host command has its stand-in", () => {
  const pane = readFileSync(new URL("../src/components/machinePane/MachinePane.tsx", import.meta.url), "utf8");
  assert.match(pane, /isTauri \? workbenches\.machines\.toolsView\(id\) : null/);
  assert.match(pane, /itemWidth=\{64\}/);
  const host = readFileSync(new URL("../src/platform/host.ts", import.meta.url), "utf8");
  assert.match(host, /connector_tool_table_command: \(\) => notInTheBrowser/);
});

test("a refusal that names no row field shows in the failure line only (11.8)", () => {
  const inLine = view({ write: write({ state: "invalid", text: "tools: too many", line: "Not saved: tools: too many" }) });
  assert.equal(fieldWrite(inLine, 7, "feed_mm_min"), null);
  const underField = view({ write: write({ state: "invalid", text: "tools[0].feed_mm_min: no", line: null, target: { number: 7, field: "feed_mm_min" } }) });
  assert.equal(fieldWrite(underField, 7, "feed_mm_min")?.state, "invalid");
});

test("C38 the count line names the connector and the rows; the row words come from the session", () => {
  const src = readFileSync(new URL("../src/lib/machineToolTable.ts", import.meta.url), "utf8");
  assert.doesNotMatch(src, /this app is a member|No length|In the table as T\$\{|"Blank tool"|Length \$\{|replaceAll/, "the words are Rust's, not the page's");
  assert.equal(isWriting(view({ write: write({ op: "delete", key: "7" }) }), "delete", "7"), true);
  assert.equal(isWriting(view({ write: write({ op: "delete", key: "7" }) }), "add"), false);
});

test("11.8 a row keeps its key while a push moves it, and a renumbered row keeps the key of its old number", () => {
  const at = (...rows: [number, string | null][]) => rows.map(([number, toolId]) => ({ number, toolId }));
  const empty = { keys: new Map<number, string>(), toolIds: new Map<number, string | null>(), counter: 0 };
  const first = nextRowKeys(empty, at([1, null], [2, null], [7, "flat-3"]), null);
  assert.deepEqual([...first.keys.values()], ["row-0", "row-1", "row-2"]);
  // another owner deleted T1: T7 is now at index 1 and keeps its key
  const moved = nextRowKeys(first, at([2, null], [7, "flat-3"]), null);
  assert.deepEqual([...moved.keys], [[2, "row-1"], [7, "row-2"]]);
  // T7 renumbered to 5 here: the row keeps its key, the number 7 is gone
  const renamed = nextRowKeys(moved, at([2, null], [5, "flat-3"]), { from: 7, to: 5 });
  assert.equal(renamed.keys.get(5), "row-2");
  // another owner renumbered the library row 5 to 8: the same tool keeps the key
  const other = nextRowKeys(renamed, at([2, null], [8, "flat-3"]), null);
  assert.equal(other.keys.get(8), "row-2");
  // a blank row that left is not matched by a new blank row; a new row gets a new key
  const added = nextRowKeys(other, at([2, null], [8, "flat-3"], [9, null]), { from: 5, to: 9 });
  assert.equal(added.keys.get(9), "row-3");
  assert.equal(added.counter, 4);
});

test("11.8, 11.9 the tab forgets its failure on close, sends the focus to its region, and a busy add or a delete on its way does nothing", () => {
  const tab = readFileSync(new URL("../src/components/machinePane/ToolsTab.tsx", import.meta.url), "utf8");
  assert.match(tab, /useEffect\(\(\) => \(\) => forget\.current\(id\), \[id\]\)/);
  assert.match(tab, /last\.isConnected/);
  assert.match(tab, /root\.focus\(\)/);
  assert.match(tab, /key=\{rowKeys\.keys\.get\(row\.number\)\}/);
  const bar = readFileSync(new URL("../src/components/machinePane/ToolAddBar.tsx", import.meta.url), "utf8");
  assert.match(bar, /closeOnOutside\n\s+busy=\{adding\}/);
  const rowView = readFileSync(new URL("../src/components/machinePane/ToolRowView.tsx", import.meta.url), "utf8");
  assert.match(rowView, /if \(!view\.editable \|\| deleting\) return;/);
  assert.match(rowView, /\{hasChanger \? \(/, "a read-only body shows the pocket whenever there is a changer");
  const hook = readFileSync(new URL("../src/hooks/useWorkbenches.ts", import.meta.url), "utf8");
  assert.match(hook, /toolsForget: \(id: string\) => void run\(\(session\) => session\.machine_tool_failure_forget\(id\)\)/);
});
