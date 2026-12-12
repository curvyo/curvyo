// `specs/qg91-machine-heads` slice 1 in the front end: the Heads section of a maker's laser with
// its inline delete (criteria 1, 2, 8), the Head pick of the page's Machine group (criterion 3),
// the decoder of the rows, and the whole flow through the browser session (needs
// `npm run build:wasm`): add, edit, pick, undo (criteria 2, 3, 6).

import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { after, before, test } from "node:test";

import { decodeMachinesView } from "../src/lib/machinesView.ts";

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
let server: Server;

before(async () => {
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as Server;
});

after(async () => {
  await server.close();
});

const SRC = path.resolve(import.meta.dirname, "..", "src");
const BINDINGS = path.join(SRC, "wasm-bindings");
const WASM = path.join(BINDINGS, "curvyo_editor_wasm_bg.wasm");
const skipWasm = { skip: !existsSync(WASM) };
const noop = () => undefined;

async function render(module: string, name: string, props: Record<string, unknown>): Promise<string> {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule(module);
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded[name] as never, props));
  return dom.renderToString(element as never);
}

const arm = (armed: string | null) => ({ armed, status: "", press: noop, disarm: noop });
const heads = {
  machine_feed: "24000",
  rows: [
    { id: "h1", name: "LU3-40A 40 W", power: "40", max_feed: "18000" },
    { id: "h2", name: "LU3-40A 20 W", power: "20", max_feed: "18000" },
    { id: "h3", name: "Laser 10 W", power: "10", max_feed: "" },
  ],
};
const row = { id: "m1", name: "Ortur LM3", line2: "", builtin: false, used: true, fields: [], connection: null, workAreas: null, tools: null, heads };
const group = (armed: string | null = null, rowHeads = heads) =>
  render("/src/components/workbench/HeadsGroup.tsx", "HeadsGroup", {
    row: { ...row, heads: rowHeads },
    heads: rowHeads,
    workbenches: { machines: { addHead: () => true, set: () => ({}) } },
    onReturnFocus: noop,
    arm: arm(armed),
  });

test("1 a machine's Heads section is a heading with + Head and no empty text", async () => {
  const empty = await group(null, { machine_feed: "6000", rows: [] });
  assert.match(empty, /<h3[^>]*>Heads<\/h3>/);
  assert.match(empty, /aria-label="Add head to Ortur LM3"/);
  assert.doesNotMatch(empty, /data-arm-zone/, "no head, no row");
});

test("2 a head has a Name, a Power and a Max feed with its units; an empty feed shows the machine's value", async () => {
  const html = await group();
  assert.equal([...html.matchAll(/data-arm-zone="head:m1:\d"/g)].length, 3);
  assert.match(html, /aria-label="Name"[^>]*value="LU3-40A 40 W"/);
  assert.match(html, /aria-label="Power, watts"[^>]*value="40"/);
  assert.match(html, /aria-label="Max feed, millimetres per minute"[^>]*value="18000"/);
  // The third head has no feed: the machine's, as a derived placeholder with its description.
  assert.match(html, /placeholder="24,000"/);
  assert.match(html, /aria-description="Machine&#x27;s value, 24,000"/);
  assert.match(html, /field-derived-fg/);
  assert.match(html, /mm\/min/);
});

test("8 every head has the inline delete trash, the last one too, and an armed row turns soft red", async () => {
  const one = await group(null, { machine_feed: "6000", rows: [heads.rows[0]] });
  assert.match(one, /data-arm-trash="head:m1:0"/, "the last head has a trash");
  assert.match(one, /aria-label="Delete LU3-40A 40 W"/);
  const armed = await group("head:m1:1");
  assert.match(armed, /aria-label="Press again to delete LU3-40A 20 W\."/);
  assert.match(armed, /bg-\[var\(--destructive-soft\)\]/);
  const source = readFileSync(new URL("../src/components/workbench/HeadsGroup.tsx", import.meta.url), "utf8");
  assert.doesNotMatch(source, /setArmed|window\.confirm|<dialog/);
});

const picker = (headPick: unknown) => ({
  family: "laser",
  id: "m1",
  name: "Ortur LM3",
  state: null,
  profiles: [{ id: "m1", name: "Ortur LM3", detail: "", chosen: true }],
  workAreas: null,
  workAreaName: null,
  workAreaNotice: null,
  heads: headPick,
});
const machineGroup = async (headPick: unknown) => {
  (globalThis as Record<string, unknown>).window = { localStorage: { getItem: () => null, setItem: () => undefined } };
  const html = await render("/src/components/workbench/MachinesTab.tsx", "MachineGroup", {
    picker: picker(headPick),
    workbenches: { output: { pick: noop, pickHead: () => true } },
    onOpenMachines: noop,
    onReturnFocus: noop,
  });
  // The browser session below must not see a window.
  delete (globalThis as Record<string, unknown>).window;
  return html;
};

test("3 the page shows the Head pick under the profile row while its machine has heads, none without", async () => {
  const html = await machineGroup({
    name: "LU3-40A 40 W",
    rows: [
      { id: "h1", name: "LU3-40A 40 W", detail: "40 W · 18,000 mm/min", chosen: true },
      { id: "h3", name: "Laser 10 W", detail: "10 W", chosen: false },
    ],
  });
  assert.match(html, /Head: LU3-40A 40 W/);
  assert.ok(html.indexOf("Edit machine") < html.indexOf("Head: LU3-40A 40 W"), "under the profile row");
  assert.doesNotMatch(await machineGroup(null), /Head:/);
});

test("the Machines tab's rows decode the heads, a built-in has none", () => {
  const base = { id: "a", name: "A", line2: "", builtin: false, used: false, fields: [], connection: null, work_areas: null, tools: null };
  const view = JSON.stringify({
    sections: [{ family: "laser", process: "p", word: "Laser", active: true, notices: [], rows: [{ ...base, heads }, { ...base, id: "b", builtin: true }] }],
    follow: null,
  });
  const decoded = decodeMachinesView(view);
  assert.equal(decoded?.sections[0].rows[0].heads?.rows.length, 3);
  assert.equal(decoded?.sections[0].rows[0].heads?.machine_feed, "24000");
  assert.equal(decoded?.sections[0].rows[1].heads, undefined);
  const broken = JSON.stringify({ sections: [{ family: "laser", process: "p", word: "L", active: true, notices: [], rows: [{ ...base, heads: { machine_feed: 1, rows: [] } }] }], follow: null });
  assert.equal(decodeMachinesView(broken)?.sections[0].rows[0].heads, undefined, "a broken value shows nothing");
});

type Session = {
  add_page_of_kind: (kind: string, profile: string) => string;
  duplicate_machine: (id: string, random: Uint8Array, now: number) => string;
  add_machine_head: (id: string, random: Uint8Array, now: number) => boolean;
  set_machine_value: (id: string, key: string, text: string, now: number) => string;
  pick_output_profile: (id: string) => boolean;
  pick_machine_head: (id: string) => boolean;
  machines_view_json: () => string;
  manufacturing_view_json: () => string;
};

async function open(): Promise<Session> {
  const bindings = (await import(path.join(BINDINGS, "curvyo_editor_wasm.js"))) as {
    initSync: (options: { module: BufferSource }) => unknown;
    WasmSession: new (peer: bigint) => Session;
  };
  bindings.initSync({ module: readFileSync(WASM) });
  return new bindings.WasmSession(160n);
}

test("2, 3, 6 the browser session adds heads, edits them and the page picks one", skipWasm, async () => {
  const s = await open();
  assert.notEqual(s.add_page_of_kind("curvyo.laser", "generic-laser"), "");
  const id = s.duplicate_machine("generic-laser", new Uint8Array(16).fill(5), 1);
  assert.notEqual(id, "");
  for (let n = 0; n < 2; n++) assert.equal(s.add_machine_head(id, new Uint8Array(16).fill(40 + n), 2), true);
  assert.equal(s.set_machine_value(id, "head.0.name", "LU3-40A 40 W", 3), "{}");
  assert.equal(s.set_machine_value(id, "head.0.feed", "3000", 3), "{}");
  assert.deepEqual(JSON.parse(s.set_machine_value(id, "head.0.power", "0", 3)), { error: "Power is 0.1 to 1,000 W." });
  assert.equal(s.pick_output_profile(id), true);
  const rows = (): string[] => JSON.parse(s.manufacturing_view_json()).picker.heads.rows.map((r: { name: string; chosen: boolean }) => `${r.chosen ? "*" : ""}${r.name}`);
  assert.deepEqual(rows(), ["*LU3-40A 40 W", "Head 2"]);
  const second = JSON.parse(s.manufacturing_view_json()).picker.heads.rows[1].id as string;
  assert.equal(s.pick_machine_head(second), true);
  assert.deepEqual(rows(), ["LU3-40A 40 W", "*Head 2"]);
  // The undo step itself is tested in the session (`heads_tests.rs`); `undo` aborts under Node.
  const view = decodeMachinesView(s.machines_view_json());
  const mine = view?.sections.flatMap((section) => section.rows).find((r) => r.id === id);
  assert.equal(mine?.heads?.rows[0].max_feed, "3000");
  assert.equal(mine?.heads?.machine_feed, "6000");
});
