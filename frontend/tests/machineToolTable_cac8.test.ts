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
  countLine,
  decodeToolsView,
  failureLine,
  fieldWrite,
  flushToolTableWrite,
  focusAfterDelete,
  isWriting,
  plainValues,
  pocketFailure,
  pocketRows,
  rowLine,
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
    toolId: "flat-3",
    link: "library",
    libraryName: "Flat 3 mm",
    pocket: 2,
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
  return { state: "owner", line: null, connector: "workshop-pi", editable: true, count: 1, hasChanger: true, rows: [row()], add: null, write: null, ...patch };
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

test("C38 words of a row: pocket only with a changer, length, and the missing library link", () => {
  assert.equal(rowLine(row()), "Pocket 3 · Length 38 mm");
  assert.equal(rowLine(row({ pocketLabel: null, length: null })), "No length");
  assert.equal(rowLine(row({ pocketLabel: "No pocket", length: null, link: "missing" })), "No pocket · No length · Not in your library");
  assert.equal(countLine(view({ count: 3 })), "workshop-pi · 3");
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
    { id: "flat-3", name: "Flat 3 mm", line: "Ø 3 mm · 2 flutes", kind: "flat", inTable: 7 },
    { id: "ball-2", name: "Ball 2 mm", line: "Ø 2 mm · 2 flutes", kind: "ball", inTable: null },
  ]);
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

test("the failure line is the session's, never while a write is on its way", () => {
  assert.equal(failureLine(view()), null);
  assert.equal(failureLine(view({ write: write({}) })), null);
  assert.equal(failureLine(view({ write: write({ op: "delete", state: "lost", line: "Not deleted: Connection lost" }) })), "Not deleted: Connection lost");
  assert.equal(isWriting(view({ write: write({ op: "delete", key: "7" }) }), "delete", "7"), true);
  assert.equal(isWriting(view({ write: write({ op: "delete", key: "7" }) }), "add"), false);
});

test("C25 a pocket pick's failure is told in the tab, its writing state is not", () => {
  const w = (state: "writing" | "invalid" | "changed" | "lost", text?: string) => ({ key: "pocket", state, text, at_ms: 1 });
  assert.equal(pocketFailure(w("writing")), null);
  assert.equal(pocketFailure(w("changed")), "Changed by another owner. Nothing was stored.");
  assert.equal(pocketFailure(w("invalid", "no such pocket")), "Not saved: no such pocket");
  assert.equal(pocketFailure(w("lost")), "Not saved: Connection lost");
  assert.equal(pocketFailure({ key: "program", state: "lost", at_ms: 1 }), null);
  assert.equal(pocketFailure(null), null);
});

test("the focus after a delete goes to the next row, else the previous, else the Add button", () => {
  const rows = [row({ number: 1 }), row({ number: 2 }), row({ number: 3 })];
  assert.equal(focusAfterDelete(rows, 2), 3);
  assert.equal(focusAfterDelete(rows, 3), 2);
  assert.equal(focusAfterDelete([row({ number: 1 })], 1), null);
});

test("C38 a read-only row shows only the cutting values that are set", () => {
  assert.deepEqual(plainValues(row()), ["Feed 1,200 mm/min", "Plunge 300 mm/min", "Spindle 18,000 rpm", "Step-down 1 mm"]);
  assert.deepEqual(plainValues(row({ feed: null, plunge: null, spindle: null, stepDown: null })), []);
});

test("C41 the tab is not drawn in the browser build, and the host command has its stand-in", () => {
  const pane = readFileSync(new URL("../src/components/machinePane/MachinePane.tsx", import.meta.url), "utf8");
  assert.match(pane, /isTauri \? workbenches\.machines\.toolsView\(id\) : null/);
  assert.match(pane, /itemWidth=\{64\}/);
  const host = readFileSync(new URL("../src/platform/host.ts", import.meta.url), "utf8");
  assert.match(host, /connector_tool_table_command: \(\) => notInTheBrowser/);
});
