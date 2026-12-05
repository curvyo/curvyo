// The machine families UX polish (UX review 2026-12, lead decisions 2026-12-02): compact built-in
// machine rows with worded values, Add page in the body, the play bar's stitch step and second
// line, the plotter's second row, Set motif hidden while it cannot act, totals that keep a number
// with its unit, and no success notice after adding an Ink/Stitch font. Components render on the
// server through the vite harness of `machinesTabRows.test.ts`.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

import { areaLine, plainLines, plainValue } from "../src/lib/machineFieldLines.ts";
import { keepUnits } from "../src/lib/keepUnits.ts";
import { stitchStep } from "../src/lib/playKeys.ts";
import { playSecondLine } from "../src/lib/playSecondLine.ts";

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

async function render(module: string, name: string, props: Record<string, unknown>): Promise<string> {
  (globalThis as Record<string, unknown>).window ??= {};
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule(module);
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded[name] as never, props as never));
  return dom.renderToString(element as never);
}

test("P1 2: a built-in's plain values use the own body's words and thousands separators", () => {
  assert.equal(plainValue("top_left"), "Top left");
  assert.equal(plainValue("bottom_left"), "Bottom left");
  assert.equal(plainValue("on"), "On");
  assert.equal(plainValue("off"), "Off");
  assert.equal(plainValue("12000"), "12,000");
  assert.equal(plainValue("600"), "600");
  assert.equal(plainValue("GRBL"), "GRBL");
});

test("P1 1: a built-in body is compact, Width and Height on one Size line", () => {
  const f = (key: string, label: string, value: string, unit = "") => ({ key, label, value, unit, kind: "text" }) as never;
  const lines = plainLines([
    f("width", "Width", "600", "mm"),
    f("height", "Height", "400", "mm"),
    f("origin", "Origin", "bottom_left"),
    f("max_feed", "Max feed", "6000", "mm/min"),
    f("laser_mode", "Laser mode", "on"),
  ]);
  assert.deepEqual(
    lines.map((l) => [l.label, l.value]),
    [
      ["Size", "600 × 400 mm"],
      ["Origin", "Bottom left"],
      ["Max feed", "6,000 mm/min"],
      ["Laser mode", "On"],
    ],
  );
  assert.deepEqual(areaLine({ name: "150 x 250 mm", width: "150", height: "250" }), { name: "150 × 250 mm", size: null });
  assert.deepEqual(areaLine({ name: "Big hoop", width: "200", height: "300" }), { name: "Big hoop", size: "200 × 300 mm" });
});

test("P1 2, P2 12: the Machines tab words a built-in's values and puts Add page in the body", async () => {
  const row = (id: string, name: string, builtin: boolean) => ({
    id,
    name,
    line2: "600 × 400 mm · GRBL",
    builtin,
    fields: [
      { key: "width", label: "Width", value: "600", unit: "mm", kind: builtin ? "text" : "number" },
      { key: "height", label: "Height", value: "400", unit: "mm", kind: builtin ? "text" : "number" },
      { key: "origin", label: "Origin", value: "top_left", unit: "", kind: builtin ? "text" : "corner" },
    ],
    connection: null,
    workAreas: null,
    tools: null,
  });
  const view = {
    sections: [
      { family: "cnc", process: "curvyo.cnc", word: "CNC", active: true, notices: [], rows: [row("c0", "Generic GRBL router", true), row("c1", "Garage", false)] },
    ],
    follow: null,
  };
  // Rows are closed until opened (`specs/0171` criterion 6): the maker's open rows come from storage.
  (globalThis as Record<string, unknown>).window = {
    localStorage: { getItem: () => JSON.stringify(["c0", "c1"]), setItem: () => undefined },
  };
  const html = await render("/src/components/workbench/MachinesTab.tsx", "MachinesTab", {
    workbenches: { machines: { predefined: () => [], view, sizeApi: () => ({}) }, addPage: noop },
    onReturnFocus: noop,
  });
  assert.match(html, /Size<\/span><span[^>]*>600 × 400 mm/);
  assert.match(html, />Top left</);
  assert.doesNotMatch(html, /top_left</, "no raw id");
  // Add page sits in each body, after the row's name line.
  const body = html.split("data-machine-body").slice(1);
  assert.equal(body.length, 2);
  assert.match(body[0], /aria-label="Add page of Generic GRBL router"/);
  assert.match(body[1], /aria-label="Add page of Garage"/);
});

test("P1 5: an arrow steps one needle point on an embroidery page, ten with Shift; Page keys keep 10 %", () => {
  assert.equal(stitchStep("ArrowRight", false), 1);
  assert.equal(stitchStep("ArrowLeft", false), -1);
  assert.equal(stitchStep("ArrowRight", true), 10);
  assert.equal(stitchStep("ArrowDown", true), -10);
  assert.equal(stitchStep("PageUp", false), null);
  assert.equal(stitchStep("Home", false), null);
});

test("P2 21: a CNC play bar shows its second line only while it has text", () => {
  const off = { on: false, removed: null };
  assert.equal(playSecondLine("", off), null);
  assert.equal(playSecondLine(undefined, off), null);
  assert.equal(playSecondLine("", { on: true, removed: "Removed: 12.4 cm³" }), "");
  assert.equal(playSecondLine("Load T2", off), "Load T2");
  // A plotter with clamps keeps its line even empty; a laser has none.
  assert.equal(playSecondLine("", null), "");
  assert.equal(playSecondLine(undefined, null), null);
});

test("P2 13: a number keeps its unit at a line break", () => {
  assert.equal(keepUnits("5,108 stitches · 3 colours · thread 14.2 m"), "5,108 stitches · 3 colours · thread 14.2 m");
  assert.equal(keepUnits("about 12 min"), "about 12 min");
});

test("P2 20: the plotter's rarer kinds sit in the second row, named cut kinds", async () => {
  const k = (kind: string, secondRow: boolean) => ({ kind, description: `Creates ${kind}`, secondRow });
  const html = await render("/src/components/OperationKindGroup.tsx", "OperationKindGroup", {
    kinds: [k("cut", false), k("wavy", true), k("perforate", true), k("score", false), k("draw", false)],
    onPress: noop,
    row2: { open: false, onToggle: noop, controls: "row2" },
  });
  assert.match(html, /aria-label="More cut kinds"/);
  assert.doesNotMatch(html, /aria-label="Wavy"/, "row 2 is closed");
  assert.match(html, /aria-label="Score"/);
});

test("0160 195 to 197: the kind group's >> shows the extras beside it and << after them", async () => {
  const k = (kind: string, secondRow: boolean) => ({ kind, description: `Creates ${kind}`, secondRow });
  const kinds = [k("cut", false), k("wavy", true), k("perforate", true), k("score", false), k("deboss", true)];
  const props = { kinds, onPress: noop };
  const closed = await render("/src/components/OperationKindGroup.tsx", "OperationKindGroup", {
    ...props,
    row2: { open: false, onToggle: noop, controls: "more" },
  });
  assert.match(closed, /aria-label="More cut kinds"[^>]*aria-expanded="false"/);
  assert.doesNotMatch(closed, /aria-label="Wavy"|Fewer cut kinds/, "closed, the extras are not in the DOM");
  assert.ok(closed.indexOf('aria-label="Score"') < closed.indexOf("More cut kinds"), ">> is the last control of the kinds");
  const open = await render("/src/components/OperationKindGroup.tsx", "OperationKindGroup", {
    ...props,
    row2: { open: true, onToggle: noop, controls: "more" },
  });
  const at = (label: string) => open.indexOf(`aria-label="${label}"`);
  assert.ok(at("Score") < at("Wavy") && at("Wavy") < at("Perforate") && at("Perforate") < at("Deboss") && at("Deboss") < at("Fewer cut kinds"));
  assert.match(open, /aria-label="Fewer cut kinds"[^>]*aria-expanded="true"[^>]*aria-controls="more"/);
  assert.match(open, /id="more"[^>]*role="group"/);
  assert.doesNotMatch(open, /More cut kinds"[^>]*aria-expanded/, "one expander only");
});

test("0160 197: the Text bar keeps its chevron expander and no kind row 2 exists any more", async () => {
  const bar = readFileSync(new URL("../src/components/SelectToolbar.tsx", import.meta.url), "utf8");
  assert.doesNotMatch(bar, /OperationKindRow2/);
  const group = readFileSync(new URL("../src/components/OperationKindGroup.tsx", import.meta.url), "utf8");
  assert.doesNotMatch(group, /ChevronsDown|ExpandButton/);
  assert.match(readFileSync(new URL("../src/components/TextBar.tsx", import.meta.url), "utf8"), /ChevronsDown/);
});

test("Frage MF-MOTIF-GREY A: Set motif is hidden while it cannot act", async () => {
  const row = { id: { peer: "1", counter: 2 }, name: "Pattern stitch 1", thread: "#112233" };
  const body = (cause: string | null) => ({
    family: "embroidery",
    kind: "pattern_stitch",
    fields: { thread: "#112233", motif: null, motifCause: cause },
  });
  const props = { row, onEdit: () => "", onReturnToRow: noop, rowKey: "r", onHeight: noop };
  const greyed = await render("/src/components/panel/FamilyBody.tsx", "FamilyBodyView", { ...props, body: body("Select one path to use as the motif") });
  assert.match(greyed, /No motif/);
  assert.doesNotMatch(greyed, /Set motif/);
  const ready = await render("/src/components/panel/FamilyBody.tsx", "FamilyBodyView", { ...props, body: body(null) });
  assert.match(ready, /Set motif/);
  assert.doesNotMatch(ready, /aria-disabled="true"[^>]*>[^<]*Set motif/);
});

test("Frage MF-STITCH-NOTICE A: an added Ink/Stitch font has no notice words; refusals keep theirs", async () => {
  const loaded = await server.ssrLoadModule("/src/lib/browserStitchFonts.ts");
  const stitchNotice = loaded.stitchNotice as (name: string, outcome: string, notice?: string | null) => { kind: string; text: string };
  assert.equal(stitchNotice("curvyo_stitch_test.zip", "added").text, "");
  assert.match(stitchNotice("a.zip", "failed").text, /Nothing was added\./);
});
