// The machine families UX re-check (UX review 2026-12, "Re-check 2026-12", R1 to R4): units
// measured at the size they are drawn in, family row names that keep their width while the arrows
// show, the ruler band in the 3D view, and the Tools and Machines tab plain lines. Components
// render on the server through the vite harness of `machinesTabRows.test.ts`.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

import { plainFeeds } from "../src/lib/plainFeeds.ts";
import { rulerBand } from "../src/lib/rulerBand.ts";
import { UNIT_PX, unitGutter } from "../src/lib/unitGutter.ts";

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

const noop = () => undefined;
const source = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");

async function render(module: string, name: string, props: Record<string, unknown>): Promise<string> {
  (globalThis as Record<string, unknown>).window ??= {};
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule(module);
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded[name] as never, props as never));
  return dom.renderToString(element as never);
}

/** A canvas that measures 6 px a character at 12 px and 7 px at 14 px, while `run` runs. */
async function withMeasure<T>(run: () => Promise<T> | T): Promise<T> {
  const g = globalThis as Record<string, unknown>;
  const saved = { document: g.document, getComputedStyle: g.getComputedStyle };
  let font = "";
  g.document = {
    body: {},
    createElement: () => ({
      getContext: () => ({
        set font(value: string) {
          font = value;
        },
        measureText: (text: string) => ({ width: text.length * (font.startsWith("14px") ? 7 : 6) }),
      }),
    }),
  };
  g.getComputedStyle = () => ({ fontFamily: "Inter" });
  try {
    return await run();
  } finally {
    g.document = saved.document;
    g.getComputedStyle = saved.getComputedStyle;
  }
}

test("R1: a unit's gutter is its width at the 14 px it is drawn in, plus edge and gap", async () => {
  assert.equal(UNIT_PX, 14);
  await withMeasure(() => {
    assert.equal(unitGutter("stitches/min"), 12 * 7 + 10, "Speed of an embroidery machine");
    assert.equal(unitGutter("mm/min"), 6 * 7 + 10, "Feed and Plunge");
    assert.equal(unitGutter("mm/s"), 4 * 7 + 10, "Max speed of a plotter");
    assert.equal(unitGutter("rpm"), 3 * 7 + 10);
  });
});

test("R1: the Machines tab's fields and work areas pad by the measured unit; the Tools tab's too", async () => {
  const machine = {
    id: "m1",
    name: "W6 EU7 copy",
    line2: "DST",
    builtin: false,
    connection: null,
    fields: [
      { key: "speed", label: "Speed", value: "600", unit: "stitches/min", kind: "number" },
      { key: "max_speed", label: "Max speed", value: "800", unit: "mm/s", kind: "number" },
    ],
    workAreas: [{ name: "Big hoop", width: "200", height: "300" }],
    tools: null,
  };
  const body = await withMeasure(() =>
    render("/src/components/workbench/MachineBody.tsx", "MachineBody", {
      row: machine,
      workbenches: { machines: {} },
      onReturnFocus: noop,
      follow: null,
      arm: { armed: null, status: "", press: noop, disarm: noop },
    }),
  );
  assert.match(body, /aria-label="Speed, stitches\/min"[^>]*padding-right:94px/);
  assert.match(body, /aria-label="Max speed, mm\/s"[^>]*padding-right:38px/);
  assert.match(body, /aria-label="Width, mm"[^>]*padding-right:24px/, "a work area's mm keeps 4 px of gap");
  // The Tools tab's fields (Feed, Plunge, Spindle) go through the same measure.
  assert.match(source("components/workbench/CncToolsTab.tsx"), /gutter=\{unit \? unitGutter\(unit\) : undefined\}/);
});

/** A family or laser operation row with the fields the row view reads. */
function opRow(name: string, family: boolean) {
  return {
    id: { peer: "1", counter: 7 },
    name,
    kind: family ? "tatami" : "cut",
    section: "cutting",
    show: true,
    output: true,
    marginMm: 0,
    items: 1,
    tick: "none",
    groupInPart: null,
    unfolded: false,
    settings: null,
    source: null,
    run: null,
    numbers: [],
    accessibleName: name,
    line2: null,
    itemTabs: null,
    itemPath: null,
    burn: null,
    itemBurn: null,
    thread: null,
    body: family ? { family: "embroidery", kind: "tatami", fields: {} } : null,
  };
}

function rowProps(row: unknown, canUp: boolean, canDown: boolean, open = false) {
  return {
    row,
    height: 56,
    base: 56,
    dropping: false,
    dragSource: false,
    insertion: null,
    index: 0,
    digit: 1,
    total: 2,
    open,
    unfolded: open,
    renaming: false,
    armed: false,
    canUp,
    canDown,
    tabStop: true,
    onFocusRow: noop,
    selecting: false,
    actions: {},
  };
}

/** Line 1 of a rendered row: from the row to line 2's tooltip. */
const line1 = (html: string) => html.slice(0, html.indexOf("text-[11px]"));

test("R2: a family row's arrows lie over lines 2 and 3, so line 1 keeps the name's width", async () => {
  const module = "/src/components/panel/OperationRow.tsx";
  for (const open of [false, true]) {
    const html = await render(module, "OperationRowView", rowProps(opRow("Tatami fill 1", true), true, true, open));
    assert.doesNotMatch(line1(html), /Move Tatami fill 1|<span class="h-6 w-6 shrink-0"|<span class="w-1 shrink-0"/, "nothing beside the name takes room on hover or focus");
    assert.match(html, /data-row-arrows="true" class="absolute right-1 top-\[26px\] hidden[^"]*group-hover\/row:flex group-focus-within\/row:flex/);
    assert.match(html, /aria-label="Move Tatami fill 1 up"/);
    assert.match(html, /aria-label="Move Tatami fill 1 down"/);
  }
  const single = await render(module, "OperationRowView", rowProps(opRow("Tatami fill 1", true), false, false));
  assert.doesNotMatch(single, /data-row-arrows|Move Tatami/, "a single row keeps no room for arrows");
  // The laser row keeps its arrows in line 1, as built.
  const laser = await render(module, "OperationRowView", rowProps(opRow("Cut 1", false), false, true));
  assert.match(line1(laser), /aria-label="Move Cut 1 down"/);
});

test("R3: in the 3D view the ruler band takes the pasteboard ground, its marks hidden", () => {
  assert.deepEqual(rulerBand(true), {
    marks: "hidden",
    strip: "var(--pasteboard-bg)",
    corner: "var(--pasteboard-bg)",
    ink: "transparent",
    edge: "transparent",
  });
  assert.deepEqual(rulerBand(false), { marks: "", strip: "", corner: "var(--ruler-bg)", ink: "var(--panel-muted-fg)", edge: "var(--ruler-edge)" });
  const rulers = source("components/Rulers.tsx");
  assert.match(rulers, /rulerBand\(session\.cnc_3d_on\(\)\)/);
  assert.doesNotMatch(rulers, /parentElement, corner\]/, "the band is no longer hidden to the white behind it");
});

test("P1 2 rest, R4: a built-in tool's feeds use thousands separators; its body skips line 2", () => {
  assert.equal(
    plainFeeds("flat", { feed_mm_min: 1000, plunge_mm_min: 300, rpm: 12000, step_down_mm: 1.5 }),
    "Feed 1,000 mm/min · Plunge 300 mm/min · Spindle 12,000 rpm · Step-down 1.5 mm",
  );
  assert.equal(plainFeeds("drill", { plunge_mm_min: 200, rpm: 10000 }), "Plunge 200 mm/min · Spindle 10,000 rpm");
  assert.doesNotMatch(source("components/workbench/CncToolsTab.tsx"), /<p className=\{MUTED\}>\{tool\.line2\}<\/p>/);
});

test("R4: an own machine's read-only Output is a 12 px plain line; a form's Name keeps its edge", async () => {
  const machine = {
    id: "m1",
    name: "My cutter",
    line2: "HPGL",
    builtin: false,
    connection: null,
    fields: [
      { key: "output", label: "Output", value: "HPGL", unit: "", kind: "text" },
      { key: "max_stitch", label: "Max stitch", value: "12", unit: "mm", kind: "text", greyed: "Set by the format" },
    ],
  };
  const body = await render("/src/components/workbench/MachineBody.tsx", "MachineBody", {
    row: machine,
    workbenches: { machines: {} },
    onReturnFocus: noop,
    follow: null,
  });
  assert.match(body, /<div class="flex h-5 items-baseline justify-between gap-2 text-xs"><span[^>]*>Output<\/span><span class="shrink-0 tabular-nums[^"]*">HPGL<\/span>/);
  assert.doesNotMatch(body, /text-sm tabular-nums/, "no 14 px value among the 12 px lines");
  const form = await render("/src/components/panel/NewMaterialForm.tsx", "FormField", {
    label: "Name",
    invalid: false,
    width: 228,
    children: null,
  });
  assert.match(form, /data-field-edge="" class="w-1 shrink-0"/, "the value stops 6 px from the right edge");
  const withUnit = await render("/src/components/panel/NewMaterialForm.tsx", "FormField", {
    label: "Thickness",
    unit: "mm",
    invalid: false,
    width: 112,
    children: null,
  });
  assert.doesNotMatch(withUnit, /data-field-edge/, "a unit keeps its own edge");
});
