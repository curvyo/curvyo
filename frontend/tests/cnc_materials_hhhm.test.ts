// `specs/hhhm-cnc-materials` in the front end: the Materials group of the Tools and materials tab
// (criteria 3 to 5: an empty group is right without a hint line, a row's ranges and starters), the
// operation row's Spindle speed, Safe range, Reason and result lines (criteria 11 to 16), the page's
// Safe range slider (criterion 12) and the (i) names (criterion 21). The pieces render to static
// markup; the session side is tested in Rust.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";

type Server = {
  ssrLoadModule(url: string): Promise<Record<string, unknown>>;
  close(): Promise<void>;
};
let server: Server;

before(async () => {
  // The panel modules read `window` when they load (as the machine families tests).
  (globalThis as Record<string, unknown>).window ??= {};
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

const noop = () => undefined;

async function render(module: string, name: string, props: Record<string, unknown>): Promise<string> {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule(module);
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded[name] as never, props));
  return dom.renderToString(element as never);
}

const api = new Proxy({}, { get: () => () => "" });
const workbenches = { cnc: api } as never;

function material(over: Record<string, unknown> = {}) {
  return {
    id: "m1",
    name: "MDF",
    section: "own",
    line2: "250–500 m/min · 0.050–0.600 mm",
    cutting: [250, 500],
    fz: ["0.050", "0.600"],
    note: "",
    source: null,
    result: "= 24,000 rpm, 2,943 mm/min for Flat 3.175 mm",
    ...over,
  };
}

const GROUP = "/src/components/workbench/CncMaterialsGroup.tsx";

test("an empty Materials group shows its heading and New material and no hint line (no hint labels)", async () => {
  const html = await render(GROUP, "CncMaterialsGroup", { view: { cnc: { tools: [], materials: [] } }, workbenches, onReturnFocus: noop });
  assert.match(html, /aria-label="Materials"/);
  assert.match(html, /aria-label="New material"/);
  assert.doesNotMatch(html, /<p[ >]/, "no sentence at all in an empty group");
  assert.doesNotMatch(html, /add one|How to|Tip|Hint|estimate|starting point/i);
});

test("a material row names its two ranges, the dash read as 'to'; no (i) and no result line while folded", async () => {
  const html = await render(GROUP, "CncMaterialsGroup", { view: { cnc: { tools: [], materials: [material()] } }, workbenches, onReturnFocus: noop });
  assert.match(html, /aria-label="MDF, 250 to 500 m\/min · 0\.050 to 0\.600 mm"/);
  assert.match(html, /250–500 m\/min · 0\.050–0\.600 mm/);
  assert.match(html, /aria-label="Duplicate MDF"/);
  assert.doesNotMatch(html, /About cutting speed|2,943/, "folded");
});

test("the nine starters are listed before the own ones with Duplicate only (criterion 3)", async () => {
  const starter = material({ id: "builtin-mdf", name: "MDF / HDF", section: "starter", source: "customer's table book, 2026-12-08" });
  const html = await render(GROUP, "CncMaterialsGroup", { view: { cnc: { tools: [], materials: [starter, material({ id: "m9", name: "Mine" })] } }, workbenches, onReturnFocus: noop });
  assert.match(html, /aria-label="MDF \/ HDF, 250 to 500 m\/min/);
  assert.match(html, /aria-label="Duplicate MDF \/ HDF"/);
  assert.doesNotMatch(html, /aria-label="Delete MDF \/ HDF"|Press again to delete MDF/, "no trash on a starter");
  assert.ok(html.indexOf("MDF / HDF") < html.indexOf("Mine"), "starters first");
});

const operationBody = (fields: Record<string, unknown>) => ({
  family: "cnc",
  kind: "profile",
  fields: { side: "outside", direction: "conventional", depth_mm: 4, tool: "t1", feed_mm_min: 2943, plunge_mm_min: 1177, ...fields },
  tools: [{ id: "t1", name: "Flat 3.175 mm", line2: "" }],
});

async function operationRow(fields: Record<string, unknown>): Promise<string> {
  return render("/src/components/panel/FamilyBody.tsx", "FamilyBodyView", {
    row: { id: { peer: "1", counter: 2 }, name: "Profile 1", thread: null },
    rowKey: "r1",
    onHeight: noop,
    body: operationBody(fields),
    onEdit: () => "",
    onReturnToRow: noop,
  });
}

test("an operation row on a CNC material shows Spindle speed, Safe range with its (i), the Reason, the result lines and the Step-down box", async () => {
  const html = await operationRow({
    rpm: 24000,
    rpmLine: "Material",
    rpmReasons: ["Spindle-limited: cutting speed 239 m/min, below the material's range."],
    feedLine: "Material",
    feedReasons: [],
    plungeLine: "Material",
    plungeReasons: [],
    stepDown_mm: 1.588,
    stepDownLine: "Default · 50 % of diameter",
    cuts: "Cuts at 239 m/min, 0.061 mm per tooth",
    window: "Window 0.050 to 0.095 mm for 3.175 mm",
    safeRangeShown: true,
    safeRange: 25,
    safeRangeOwn: false,
    safeRangeLine: "Page",
    resetLabel: "Reset to material",
  });
  assert.match(html, /Spindle speed/);
  assert.match(html, /Spindle-limited: cutting speed 239 m\/min, below the material&#x27;s range\./);
  assert.match(html, /Cuts at 239 m\/min, 0\.061 mm per tooth/);
  assert.match(html, /Window 0\.050 to 0\.095 mm for 3\.175 mm/);
  assert.match(html, /aria-label="Step-down 1\.588 mm, Default · 50 % of diameter"/);
  assert.match(html, /aria-label="About safe range"/);
  assert.doesNotMatch(html, /About feed|About spindle speed|About chip load|About cutting speed/, "the only (i) of an operation row is Safe range");
  assert.doesNotMatch(html, /Reset to page/, "while it follows the page");
});

test("an operation with its own position and a typed number shows both Resets and the typed line", async () => {
  const html = await operationRow({
    rpm: 18000,
    rpmTyped: true,
    rpmLine: "Typed · Material 24,000",
    rpmReasons: [],
    feedTyped: true,
    feedLine: "Typed · Material 2,943",
    plungeLine: "Material",
    stepDown_mm: 1.588,
    stepDownLine: "Default · 50 % of diameter",
    safeRangeShown: true,
    safeRange: 50,
    safeRangeOwn: true,
    safeRangeLine: "Typed · Page 25 %",
    resetLabel: "Reset to material",
  });
  assert.match(html, /Typed · Material 24,000/);
  assert.match(html, /Typed · Page 25 %/);
  assert.match(html, /Reset to material/);
  assert.match(html, /Reset to page/);
});

test("a row of an older session (no Source lines) keeps its old Tool line and Reset to tool", async () => {
  const html = await operationRow({ feed_mm_min: 600, plunge_mm_min: 300, feedTyped: true, toolFeed: 800 });
  assert.match(html, /Tool (<!-- -->)?800/);
  assert.match(html, /Reset to tool/);
  assert.doesNotMatch(html, /About safe range|Spindle speed/);
});

test("the page's Safe range slider has the percent, Careful and Bold, the two result lines and its (i)", async () => {
  const html = await render("/src/components/panel/CncSafeRange.tsx", "CncSafeRange", {
    value: 25,
    line: "Flat 3.175 mm: 313 m/min, 0.061 mm per tooth",
    window: "Window 0.050 to 0.095 mm",
    onSet: () => "",
    onReturnFocus: noop,
  });
  assert.match(html, /role="slider"/);
  assert.match(html, /aria-valuetext="25 %, 313 m\/min, 0\.061 mm per tooth"/);
  assert.match(html, /Careful/);
  assert.match(html, /Bold/);
  assert.match(html, /Flat 3\.175 mm: 313 m\/min, 0\.061 mm per tooth/);
  assert.match(html, /Window 0\.050 to 0\.095 mm/);
  assert.match(html, /aria-label="About safe range"/);
});

test("the slider's keys: arrows 5, Page 25, Home 0, End 100; a position snaps to 5 %", async () => {
  const mod = (await server.ssrLoadModule("/src/lib/safeRange.ts")) as unknown as {
    safeAfterKey: (v: number, k: string) => number | null;
    safeAtPosition: (x: number, w: number) => number;
  };
  assert.equal(mod.safeAfterKey(25, "ArrowRight"), 30);
  assert.equal(mod.safeAfterKey(25, "ArrowDown"), 20);
  assert.equal(mod.safeAfterKey(25, "PageUp"), 50);
  assert.equal(mod.safeAfterKey(10, "PageDown"), 0);
  assert.equal(mod.safeAfterKey(25, "Home"), 0);
  assert.equal(mod.safeAfterKey(25, "End"), 100);
  assert.equal(mod.safeAfterKey(25, "a"), null);
  assert.equal(mod.safeAtPosition(87, 200), 45);
  assert.equal(mod.safeAtPosition(-5, 200), 0);
  assert.equal(mod.safeAtPosition(500, 200), 100);
});
