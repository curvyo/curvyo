// ADR 0098 in the front end: every family page answers the laser's Operations tab, output group
// and tabs; the Machines tab and the Machine group decode and draw; the Kind switch of Add page is
// symbol buttons. The session parts need `npm run build:wasm`.

import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { after, before, test } from "node:test";

import { decodeMachinesView } from "../src/lib/machinesView.ts";
import { decodeOperationsText } from "../src/lib/operationsView.ts";
import { decodeOutputGroupText } from "../src/lib/outputView.ts";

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

type Session = {
  add_page_of_kind: (kind: string, profile: string) => string;
  operations_view_json: () => string;
  output_group_json: () => string;
  machines_view_json: () => string;
  manufacturing_view_json: () => string;
};

async function open(): Promise<Session> {
  const bindings = (await import(path.join(BINDINGS, "curvyo_editor_wasm.js"))) as {
    initSync: (options: { module: BufferSource }) => unknown;
    WasmSession: new (peer: bigint) => Session;
  };
  bindings.initSync({ module: readFileSync(WASM) });
  return new bindings.WasmSession(98n);
}

test("ADR 0098 decision 3: a family page decodes in the laser's Operations and Output views", skipWasm, async () => {
  const s = await open();
  for (const [kind, extension] of [
    ["curvyo.cutter", "svg"],
    ["curvyo.embroidery", "dst"],
    ["curvyo.cnc", "nc"],
  ] as const) {
    assert.notEqual(s.add_page_of_kind(kind, ""), "");
    const operations = decodeOperationsText(s.operations_view_json());
    assert.ok(operations, kind);
    assert.deepEqual(operations.rows, []);
    const output = decodeOutputGroupText(s.output_group_json());
    assert.ok(output, kind);
    assert.equal(output.start, null, "no Start pick on a family page");
    assert.equal(output.export.extension, extension);
  }
});

test("ADR 0098 decision 4: the Machines tab lists every family, the page's first", skipWasm, async () => {
  const s = await open();
  s.add_page_of_kind("curvyo.embroidery", "");
  const view = decodeMachinesView(s.machines_view_json());
  assert.ok(view);
  assert.equal(view.sections[0].family, "embroidery");
  assert.ok(view.sections[0].active);
  assert.deepEqual(new Set(view.sections.map((x) => x.family)), new Set(["laser", "plotter", "embroidery", "cnc"]));
  const picker = JSON.parse(s.manufacturing_view_json()).picker;
  assert.equal(picker.name, "W6 EU7");
  assert.equal(picker.state, null);
});

test("UX unify 4.1: the Machine group has the pick, the … and the state row", async () => {
  const workbenches = { output: { pick: () => true, reset: () => true, saveAs: () => "" } };
  // The tab's module chain (the connector and size offer) reads the host at load.
  const g = globalThis as Record<string, unknown>;
  g.window ??= {};
  const html = await render("/src/components/workbench/MachinesTab.tsx", "MachineGroup", {
    picker: { family: "cnc", id: "x", name: "Router", state: "missing", profiles: [] },
    workbenches,
    onOpenMachines: noop,
    onReturnFocus: noop,
  });
  assert.match(html, /aria-label="Edit machine Router"/);
  assert.match(html, /Not in your machines/);
  assert.match(html, /aria-label="Save as machine"/);
});

test("UX unify 3: the Kind switch is symbol buttons named by the kind word", async () => {
  const kinds = [
    { id: "drawing", label: "Drawing", icon: "pen-tool", workbench: "vector" },
    { id: "curvyo.cnc", label: "CNC", icon: "drill", workbench: "manufacturing" },
  ];
  const html = await render("/src/components/panel/AddPageGroup.tsx", "AddPageGroup", {
    kinds,
    profiles: [],
    familyProfiles: { "curvyo.cnc": [] },
    onAdd: () => "",
    onCancel: noop,
  });
  assert.match(html, /role="radio"[^>]*aria-label="CNC"|aria-label="CNC"[^>]*role="radio"/);
  assert.doesNotMatch(html, /<span class="truncate">CNC<\/span>/);
});

test("UX unify 6 and 8: a family row's unfolded body draws its white fields and strips", async () => {
  const row = { id: { peer: "1", counter: 2 }, name: "Profile 1", thread: null };
  const cnc = await render("/src/components/panel/FamilyBody.tsx", "FamilyBodyView", {
    row,
    body: {
      family: "cnc",
      kind: "profile",
      fields: { side: "outside", direction: "climb", depth_mm: 10, tool: "t1", feed_mm_min: 800, plunge_mm_min: 300 },
      tools: [{ id: "t1", name: "Flat 3.175 mm", line2: "" }],
    },
    onEdit: () => "",
    onReturnToRow: noop,
  });
  assert.match(cnc, /aria-label="Side"/);
  assert.match(cnc, /role="spinbutton"[^>]*aria-label="Depth, mm"/, "Frage 438 A: the Value field with its bar");
  const stitch = await render("/src/components/panel/FamilyBody.tsx", "FamilyBodyView", {
    row: { ...row, thread: "#112233" },
    body: { family: "embroidery", kind: "running", fields: { stitch_length_mm: 2.5, repeats: 1, thread: "#112233" } },
    onEdit: () => "",
    onReturnToRow: noop,
  });
  assert.match(stitch, /aria-label="Repeats"/);
  assert.match(stitch, /#112233/);
});

test("UX unify 4.3: Width and Height share a row at 112 px, the rest (the 0150 fields too) 228", async () => {
  const { machineFieldLines } = await import("../src/lib/machineFieldLines.ts");
  const f = (key: string, kind = "number") => ({ key, label: key, value: "1", unit: "mm", kind }) as never;
  const lines = machineFieldLines([
    f("width"),
    f("height"),
    f("origin", "corner"),
    f("max_feed"),
    f("max_power"),
    f("default_power"),
    f("default_speed"),
    f("z_travel_mm"),
  ]);
  assert.deepEqual(
    lines.map((l) => [l.fields.map((x: { key: string }) => x.key).join("+"), l.width]),
    [
      ["width+height", 112],
      ["origin", 228],
      ["max_feed", 228],
      ["max_power", 228],
      ["default_power", 228],
      ["default_speed", 228],
      ["z_travel_mm", 228],
    ],
  );
  const builtin = machineFieldLines([f("width", "text"), f("height", "text")]);
  assert.equal(builtin.length, 2, "plain lines of a built-in stay one per line");
});

test("0160 5.3 and 0161 6.3: the thread is a colour pick, the CNC tool a pick with one tool too", async () => {
  const row = { id: { peer: "1", counter: 2 }, name: "Profile 1", thread: "#C8102E" };
  const stitch = await render("/src/components/panel/FamilyBody.tsx", "FamilyBodyView", {
    row,
    body: { family: "embroidery", kind: "satin", fields: { zigzag_spacing_mm: 0.4, thread: "#C8102E" } },
    onEdit: () => "",
    onReturnToRow: noop,
  });
  assert.match(stitch, /aria-label="Thread, #C8102E"/);
  assert.match(stitch, /aria-expanded="false"/);
  assert.doesNotMatch(stitch, /aria-label="Thread, hex"/, "no hex field until the pick opens");
  const cnc = await render("/src/components/panel/FamilyBody.tsx", "FamilyBodyView", {
    row: { ...row, thread: null },
    body: {
      family: "cnc",
      kind: "profile",
      fields: { side: "outside", direction: "conventional", depth_mm: 10, tool: "t1", feed_mm_min: 600, plunge_mm_min: 300, feedTyped: true },
      tools: [{ id: "t1", name: "Flat 3.175 mm", line2: "" }],
    },
    onEdit: () => "",
    onReturnToRow: noop,
  });
  assert.match(cnc, /aria-label="Tool, Flat 3.175 mm"/);
  assert.match(cnc, /Reset to tool/);
});

test("Browser pass 2: a unit longer than two characters gets the laser's 52 px gutter (machine fields)", async () => {
  const { unitGutter } = await import("../src/lib/unitGutter.ts");
  assert.equal(unitGutter("mm/s"), 52);
  assert.equal(unitGutter("mm/min"), 52);
  assert.equal(unitGutter("mm"), undefined, "a short unit keeps the field's default");
  assert.equal(unitGutter("%"), undefined);
  const row = { id: { peer: "1", counter: 2 }, name: "Cut 1", thread: null };
  const plotter = await render("/src/components/panel/FamilyBody.tsx", "FamilyBodyView", {
    row,
    body: { family: "plotter", kind: "cut", fields: { pressure: 40, passes: 1, speed: 200 } },
    onEdit: () => "",
    onReturnToRow: noop,
  });
  // Frage 438 A: the plotter's numbers are Value fields; the bar of Speed ends at the machine's Max speed.
  assert.match(plotter, /role="spinbutton"[^>]*aria-label="Speed, mm\/s"[^>]*aria-valuemax="800"/);
  assert.match(plotter, /role="spinbutton"[^>]*aria-label="Pressure, %"/);
  const g = globalThis as Record<string, unknown>;
  g.window ??= {};
  const machine = {
    id: "m1",
    name: "My cutter",
    line2: "HPGL",
    builtin: false,
    connection: null,
    fields: [{ key: "max_speed", label: "Max speed", value: "800", unit: "mm/s", kind: "number" }],
  };
  const body = await render("/src/components/workbench/MachineBody.tsx", "MachineBody", {
    row: machine,
    workbenches: { machines: {} },
    onReturnFocus: noop,
    follow: null,
  });
  assert.match(body, /aria-label="Max speed, mm\/s"[^>]*padding-right:52px/);
});

test("Browser pass 2: a long machine name ends in an ellipsis with the full name as tooltip", async () => {
  const g = globalThis as Record<string, unknown>;
  g.window ??= {};
  const name = "Generic HPGL cutter copy with a very long name";
  const view = {
    sections: [
      {
        family: "plotter",
        word: "Plotter",
        active: true,
        notices: [],
        rows: [{ id: "m1", name, line2: `${name} · HPGL`, builtin: false, connection: null, fields: [] }],
      },
    ],
    follow: null,
  };
  const html = await render("/src/components/workbench/MachinesTab.tsx", "MachinesTab", {
    workbenches: { machines: { predefined: () => [], view } },
    onReturnFocus: noop,
  });
  assert.match(html, new RegExp(`<span class="w-full truncate[^"]*">${name}</span>`));
  // The full name is the shared tooltip, never a native title (`0164` F54).
  assert.doesNotMatch(html, /title="/);
  const source = readFileSync(path.join(SRC, "components/workbench/MachinesTab.tsx"), "utf8");
  assert.match(source, /<Tooltip content=\{row\.name\}/);
});

test("Browser pass 3: a long unit keeps room for its whole word, a left value clears its label", async () => {
  const { unitGutter } = await import("../src/lib/unitGutter.ts");
  assert.equal(unitGutter("mm/min"), 52, "the laser's units keep 52 px");
  assert.equal(unitGutter("stitches/min"), 90, "12 characters need 90 px");
  const row = {
    id: "m1",
    name: "W6 EU7 copy",
    line2: "DST",
    builtin: false,
    connection: null,
    fields: [{ key: "speed", label: "Speed", value: "600", unit: "stitches/min", kind: "number" }],
    workAreas: [{ name: "150 x 250 mm", width: "150", height: "250" }],
    tools: null,
  };
  const body = await render("/src/components/workbench/MachineBody.tsx", "MachineBody", {
    row,
    workbenches: { machines: {} },
    onReturnFocus: noop,
    follow: null,
    // The Machines tab's one armed trash (customer 2026-11-29), idle.
    arm: { armed: null, status: "", press: noop, disarm: noop },
  });
  assert.match(body, /aria-label="Speed, stitches\/min"[^>]*padding-right:90px/);
  // The value clears its label by the label's measured width (`0164` W19, the shared field).
  const { fieldLabelWidth } = await import("../src/lib/fieldLabelWidth.ts");
  for (const [name, label] of [["Name", "Name"], ["Width, mm", "Width"]]) {
    const pad = Math.ceil(6 + fieldLabelWidth(label) + 8);
    assert.match(body, new RegExp(`aria-label="${name}"[^>]*padding-left:${pad}px`), name);
  }
});

const text = (html: string) => html.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");

test("0160 21.5 and 21.7: the Pattern pick draws each tile's lines; a Circular row's item part resets its centre", async () => {
  const row = { id: { peer: "1", counter: 2 }, name: "Meander 1", thread: "#112233" };
  const tiles = [
    { id: "hexagon", name: "hexagonal lattice", lines: [[1, 8, 15, 8], [8, 1, 8, 15]] },
    { id: "diamond-square", name: "diamonds and squares", lines: [[2, 2, 14, 14]] },
  ];
  const meander = await render("/src/components/panel/FamilyBody.tsx", "FamilyBodyView", {
    row,
    body: { family: "embroidery", kind: "meander", fields: { pattern: "hexagon", tiles, thread: "#112233" } },
    onEdit: () => "",
    onReturnToRow: noop,
  });
  assert.match(meander, /aria-label="Pattern, hexagonal lattice"/);
  assert.match(meander, /<line x1="1" y1="8" x2="15" y2="8"[^>]*vector-effect="non-scaling-stroke"/, "the picked tile's preview");
  const circular = (itemCentre: unknown) =>
    render("/src/components/panel/FamilyBody.tsx", "FamilyBodyView", {
      row: { ...row, name: "Circular 1" },
      body: { family: "embroidery", kind: "circular", fields: { row_spacing_mm: 0.25, thread: "#112233", itemCentre } },
      onEdit: () => "",
      onReturnToRow: noop,
    });
  assert.match(text(await circular({ own: false })), /Centroid/);
  assert.doesNotMatch(await circular({ own: false }), /aria-label="Reset centre"/);
  const own = await circular({ own: true });
  assert.match(text(own), /Own centre/);
  assert.match(own, /aria-label="Reset centre"/);
  assert.doesNotMatch(text(await circular(null)), /Centroid|Own centre/, "no item part without a selected item");
});
