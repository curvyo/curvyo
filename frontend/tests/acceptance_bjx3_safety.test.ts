// `specs/bjx3-safety-notices` slice 1 in the front end: the tick on this device (criteria 5 to 8,
// 11, 14, 15), the press that opens the checklist (1, 4), the block and its structure (1, 9, 10,
// 12), the Machines tab section (13, 14) and the wasm rule over the wire (needs `npm run build:wasm`).

import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import path from "node:path";
import { after, before, test } from "node:test";

import { decodeOutputGroup } from "../src/lib/outputView.ts";
import {
  SAFETY_TICKS_KEY,
  type SafetyNotice,
  type TickStorage,
  clearTick,
  readNotices,
  readTick,
  tickArgument,
  writeTick,
} from "../src/lib/safetyNotices.ts";
import { sendPress } from "../src/lib/sendArm.ts";

type Server = { ssrLoadModule(url: string): Promise<Record<string, unknown>>; close(): Promise<void> };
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

function memory(): TickStorage & { values: Map<string, string> } {
  const values = new Map<string, string>();
  return { values, getItem: (k) => values.get(k) ?? null, setItem: (k, v) => void values.set(k, v) };
}
const throwing: TickStorage = {
  getItem: () => {
    throw new Error("blocked");
  },
  setItem: () => {
    throw new Error("blocked");
  },
};

const notice: SafetyNotice = {
  family: "laser",
  heading: "Laser safety",
  version: 1,
  hazards: [
    { word: "Beam", text: "Never look into the beam or its reflections." },
    { word: "Glasses", text: "Wear glasses rated for your laser, also when framing." },
  ],
  closing: ["The Stop in the app does not replace the emergency stop on the machine.", "You operate the machine at your own responsibility."],
};

async function render(module: string, name: string, props: Record<string, unknown>): Promise<string> {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule(module);
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded[name] as never, props));
  return dom.renderToString(element as never);
}

test("5, 7: a tick is kept per family and read back; another family stays unticked", () => {
  const storage = memory();
  assert.equal(readTick("laser", storage), null);
  assert.equal(writeTick("laser", 3, storage), true);
  assert.equal(readTick("laser", storage), 3);
  assert.equal(readTick("cnc", storage), null);
  assert.equal(writeTick("cnc", 1, storage), true);
  assert.equal(readTick("laser", storage), 3, "a second family keeps the first");
  assert.equal(tickArgument(null), -1);
  assert.equal(tickArgument(3), 3);
});

test("14: clearing removes only that family's tick", () => {
  const storage = memory();
  writeTick("laser", 1, storage);
  writeTick("cnc", 1, storage);
  assert.equal(clearTick("laser", storage), true);
  assert.equal(readTick("laser", storage), null);
  assert.equal(readTick("cnc", storage), 1);
});

test("15: storage that throws or holds a damaged value means no tick (the notice shows)", () => {
  assert.equal(readTick("laser", throwing), null);
  assert.equal(readTick("laser", undefined), null);
  assert.equal(writeTick("laser", 1, throwing), false);
  assert.equal(clearTick("laser", throwing), false);
  for (const damaged of ["{", "[]", "null", '{"laser":"1"}', '{"laser":-1}', '{"laser":1.5}', "7"]) {
    const storage = memory();
    storage.values.set(SAFETY_TICKS_KEY, damaged);
    assert.equal(readTick("laser", storage), null, damaged);
  }
});

test("8: the tick has one home, the device's storage; no project or library code names its key", () => {
  const hits: string[] = [];
  const walk = (dir: string) => {
    for (const name of readdirSync(dir)) {
      const full = path.join(dir, name);
      if (name === "wasm-bindings") continue;
      if (statSync(full).isDirectory()) walk(full);
      else if (/\.(ts|tsx)$/.test(name) && readFileSync(full, "utf8").includes("curvyo.safety-notices")) hits.push(path.relative(SRC, full));
    }
  };
  walk(SRC);
  assert.deepEqual(hits, ["lib/safetyNotices.ts"]);
  assert.equal(SAFETY_TICKS_KEY, "curvyo.safety-notices");
});

test("1, 4: a press that would start opens the checklist when due; a send-only press never does", () => {
  const facts = { pressable: true, starts: true, armed: false, fresh: () => true };
  assert.equal(sendPress({ ...facts, checklist: true }), "checklist");
  assert.equal(sendPress({ ...facts, checklist: false }), "arm", "ticked away: today's path (5)");
  assert.equal(sendPress({ ...facts }), "arm");
  assert.equal(sendPress({ ...facts, starts: false, checklist: true }), "send", "4: only sends, no checklist");
  assert.equal(sendPress({ ...facts, fresh: () => false, checklist: true }), "ignore");
  assert.equal(sendPress({ ...facts, pressable: false, checklist: true }), "ignore");
  assert.equal(sendPress({ ...facts, armed: true, checklist: true }), "sendAndStart", "Confirm runs the armed path");
});

test("1: the send button's family comes as data", () => {
  const group = decodeOutputGroup({
    machine: "m",
    checks: [],
    total: null,
    export: { enabled: true, tooltip: null, file_type: "G-code", extension: "gcode" },
    send: { enabled: true, profile_id: "p", address: "a", family: "laser", starts: true, job: 1 },
    toolpath_view: false,
    controls: "full",
  });
  assert.equal(group?.send?.family, "laser");
});

test("readNotices keeps well-formed entries only", () => {
  const good = { family: "laser", heading: "Laser safety", version: 1, hazards: [{ word: "Beam", text: "x." }], closing: ["a", "b"] };
  assert.equal(readNotices(JSON.stringify([good, { ...good, version: "1" }, 7])).length, 1);
  assert.deepEqual(readNotices("nonsense"), []);
});

test("1, 9, 10, 12: the checklist is a named group with the list, the fixed lines, the tick and two buttons", async () => {
  const html = await render("/src/components/panel/SafetyChecklist.tsx", "SafetyChecklist", { notice, onCancel: noop, onConfirm: noop });
  assert.match(html, /role="group"[^>]*aria-labelledby="[^"]+"/);
  assert.match(html, /<h3[^>]*>.*Laser safety<\/h3>/);
  assert.equal((html.match(/<li/g) ?? []).length, 2);
  assert.match(html, /<span class="font-semibold">Beam\.<\/span> Never look into the beam/);
  assert.ok(html.indexOf("emergency stop") > html.indexOf("Glasses"), "the fixed lines follow the list");
  const order = ["Don&#x27;t show this again", ">Cancel<", "Confirm and start"].map((text) => html.indexOf(text));
  assert.ok(order.every((n) => n >= 0) && order[0] < order[1] && order[1] < order[2], `tick, Cancel, Confirm in order: ${order}`);
  assert.match(html, /role="checkbox"[^>]*aria-checked="false"/, "the tick starts unchecked");
  assert.doesNotMatch(html, /role="status"|role="alert"|aria-live|data-radix-tooltip|title=/, "no toast, notice or tooltip");
});

test("13, 14: the Machines tab lists the family with its switch and a folded read-only text", async () => {
  const props = {
    notices: [notice],
    shows: () => true,
    open: new Set<string>(),
    wordOf: () => "Laser",
    iconOf: () => undefined,
    onToggle: noop,
    onSwitch: noop,
    onReturnFocus: noop,
  };
  const folded = await render("/src/components/workbench/SafetyNoticesView.tsx", "SafetyNoticesView", props);
  assert.match(folded, /aria-label="Safety notices"/);
  assert.match(folded, /aria-label="Laser safety notice"[^>]*/);
  assert.match(folded, /aria-expanded="false"/);
  assert.match(folded, /aria-pressed="true"/, "on while the notice shows");
  assert.match(folded, /Show before starting/);
  assert.doesNotMatch(folded, /Never look into the beam/, "starts folded");
  const unfolded = await render("/src/components/workbench/SafetyNoticesView.tsx", "SafetyNoticesView", { ...props, open: new Set(["safety:laser"]), shows: () => false });
  assert.match(unfolded, /Never look into the beam/);
  assert.doesNotMatch(unfolded, /Confirm and start|Don&#x27;t show/, "read-only: no tick, no buttons");
  assert.match(unfolded, /aria-pressed="false"/, "off once ticked away");
});

test("1, 5, 9, 11, 13, 15: the wasm gives the laser checklist and the rule", skipWasm, async () => {
  const bindings = (await import(path.join(BINDINGS, "curvyo_editor_wasm.js"))) as {
    initSync: (options: { module: BufferSource }) => unknown;
    safety_notices_json: () => string;
    safety_notice_shows: (family: string, ticked: number) => boolean;
  };
  bindings.initSync({ module: readFileSync(WASM) });
  const [laser, ...others] = readNotices(bindings.safety_notices_json());
  assert.equal(others.length, 2, "the CNC and the plotter text follow (slices 3 and 4)");
  assert.equal(laser.family, "laser");
  assert.equal(laser.hazards.length, 8);
  assert.ok(laser.hazards.every((h) => `${h.word}. ${h.text}`.length <= 70));
  assert.equal(laser.closing.length, 2);
  assert.equal(bindings.safety_notice_shows("laser", tickArgument(null)), true);
  assert.equal(bindings.safety_notice_shows("laser", laser.version), false);
  assert.equal(bindings.safety_notice_shows("laser", laser.version - 1), true, "an older tick does not hide it");
});
