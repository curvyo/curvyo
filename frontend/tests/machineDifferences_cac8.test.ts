// `specs/cac8` slices 1 and 2 on the frontend: the block "Differs from machine" (UX notes sections
// 2, 3, 8), its one live-region line, and the removal of Read from machine and Use machine size.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";

import { announceText, createAnnouncer, decodeBlock, settingsJson } from "../src/lib/machineDifferences.ts";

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

const ROWS = [
  { key: "work_area", name: "Work area", text: "400 × 400 → 300 × 400 mm", spoken: "Curvyo 400 × 400 mm, machine 300 × 400 mm" },
  { key: "travel_z", name: "Z travel", text: "100 → 80 mm", spoken: "Curvyo 100 mm, machine 80 mm" },
];

async function render(block: unknown): Promise<string> {
  (globalThis as Record<string, unknown>).window ??= {};
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule("/src/components/workbench/MachineDifferences.tsx");
  const view = react.createElement(loaded.MachineDifferencesView as never, { block, onTake: () => undefined, onFocusTarget: () => undefined } as never);
  return dom.renderToString(react.createElement(tooltip.TooltipProvider as never, null, view));
}

test("the session's answer is read; no settings or a malformed answer is no block", () => {
  assert.deepEqual(decodeBlock('{"reported":true,"rows":[]}'), { rows: [] });
  assert.equal(decodeBlock("null"), null);
  assert.equal(decodeBlock("nonsense"), null);
  assert.equal(decodeBlock('{"reported":false,"rows":[]}'), null);
  assert.equal(settingsJson(null), "null");
  assert.equal(settingsJson(undefined), "null");
  assert.equal(settingsJson({ travel: [300, 400] }), '{"travel":[300,400]}');
});

test("a controller that reports nothing has no block and no place (criterion 1)", async () => {
  assert.equal(await render(null), "");
});

test("nothing differs: the 28 px place is kept, empty and hidden", async () => {
  const html = await render({ rows: [] });
  assert.match(html, /aria-hidden="true"/);
  assert.match(html, /data-machine-differences/);
  assert.match(html, /h-7/);
  assert.doesNotMatch(html, /<button/);
  assert.doesNotMatch(html, /Differs from machine/);
});

test("rows: the title, one button, a row per field, names and numbers, and the arrow is not read", async () => {
  const html = await render({ rows: ROWS });
  assert.match(html, /role="group"/);
  assert.match(html, /Differs from machine/);
  assert.equal((html.match(/<button/g) ?? []).length, 1, "one Take for all rows, no single-row take");
  assert.match(html, /aria-label="Take from machine"/);
  assert.match(html, /<dt[^>]*>Work area<\/dt>/);
  assert.match(html, /<dt[^>]*>Z travel<\/dt>/);
  assert.match(html, /aria-hidden="true"[^>]*>400 × 400 → 300 × 400 mm</);
  assert.match(html, /sr-only">Curvyo 400 × 400 mm, machine 300 × 400 mm</);
  assert.doesNotMatch(html, /sr-only">[^<]*→/);
  assert.doesNotMatch(html, /role="status"|toast|Tip:/i, "no notice, no hint text");
});

test("rows keep their numbers whole in the narrow column and right-aligned (UX 3)", async () => {
  const html = await render({ rows: ROWS });
  assert.match(html, /<dd[^>]*class="[^"]*\bml-auto\b/);
  assert.match(html, /<span aria-hidden="true" class="whitespace-nowrap">400 × 400 → 300 × 400 mm</);
});

test("the reader bootstraps the link: on the Document tab alone nothing else reads the pairing and a status", () => {
  const source = readFileSync(new URL("../src/components/workbench/MachineDifferences.tsx", import.meta.url), "utf8");
  assert.match(source, /useLinkEntry\(profileId, address, live, true\)/);
});

test("the block stands above the state rows of the Machine group, so nothing slides after a Take (UX 3)", () => {
  const source = readFileSync(new URL("../src/components/workbench/MachinesTab.tsx", import.meta.url), "utf8");
  assert.ok(source.indexOf("<MachineDifferences") < source.indexOf('picker.state === "differs"'));
});

test("the browser build and an unpaired machine render nothing (criterion 8)", async () => {
  (globalThis as Record<string, unknown>).window ??= {};
  const react = await import("react");
  const dom = await import("react-dom/server");
  const loaded = await server.ssrLoadModule("/src/components/workbench/MachineDifferences.tsx");
  const workbenches = { machines: { differences: () => '{"reported":true,"rows":[{"key":"k","name":"Work area","text":"a","spoken":"b"}]}', takeFromMachine: () => false } };
  const element = react.createElement(loaded.MachineDifferences as never, {
    machineId: "",
    profileId: "p1",
    address: "192.168.1.5:7461",
    workbenches,
    onFocusTarget: () => undefined,
  } as never);
  assert.equal(dom.renderToString(element as never), "", "no host, no block");
});

test("the live line reads when the set goes from empty to not empty or gains a field", () => {
  assert.equal(announceText([], ["Work area", "Z travel"]), "Differs from machine: Work area, Z travel");
  assert.equal(announceText(["Work area"], ["Work area", "Z travel"]), "Differs from machine: Work area, Z travel");
  assert.equal(announceText(["Work area", "Z travel"], ["Work area"]), "", "a field that goes is not read");
  assert.equal(announceText(["Work area"], ["Work area"]), "", "values within the set do not read");
  assert.equal(announceText(["Work area"], []), "", "never after a Take");
});

test("two places of one machine read the line once, and a return after a Take reads again", () => {
  const announcer = createAnnouncer();
  let reads = 0;
  announcer.subscribe(() => {
    reads += 1;
  });
  announcer.report("p1", ["Work area"]);
  announcer.report("p1", ["Work area"]);
  assert.equal(announcer.get(), "Differs from machine: Work area");
  assert.equal(reads, 1);
  announcer.report("p1", []);
  announcer.report("p1", []);
  assert.equal(announcer.get(), "");
  announcer.report("p1", ["Work area"]);
  assert.equal(announcer.get(), "Differs from machine: Work area");
  assert.equal(reads, 3, "empty after the Take, then the Undo reads again");
});

test("a field that leaves the set clears the line, so its return is read again (UX 8)", () => {
  const announcer = createAnnouncer();
  announcer.report("p1/page", ["A", "B"]);
  assert.equal(announcer.get(), "Differs from machine: A, B");
  announcer.report("p1/page", ["A"]);
  assert.equal(announcer.get(), "");
  announcer.report("p1/page", ["A", "B"]);
  assert.equal(announcer.get(), "Differs from machine: A, B");
});

test("the page and the Settings tab keep their own sets and still read the line once", () => {
  const announcer = createAnnouncer();
  let reads = 0;
  announcer.subscribe(() => {
    reads += 1;
  });
  announcer.report("p1/page", ["A", "B"]);
  announcer.report("p1/settings", ["A", "B"]);
  assert.equal(reads, 1);
  announcer.report("p1/page", ["A"]);
  announcer.report("p1/settings", ["A"]);
  announcer.report("p1/page", ["A", "B"]);
  announcer.report("p1/settings", ["A", "B"]);
  assert.equal(announcer.get(), "Differs from machine: A, B");
  assert.equal(reads, 3, "read, cleared, read again");
});

test("the Motion group has no Read from machine any more (Frage 5e5q A)", async () => {
  (globalThis as Record<string, unknown>).window ??= {};
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule("/src/components/workbench/MotionGroup.tsx");
  const value = (key: string) => ({ key, value: "6000", state: "default" });
  const row = {
    id: "m1",
    name: "Garage",
    builtin: false,
    connection: { connector_address: "192.168.1.5:7461", controller_port: "", baud_rate: 115200 },
    motion: { rapid: [value("rapid_x"), value("rapid_y")], acceleration: [value("acceleration_x"), value("acceleration_y")] },
  };
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded.MotionGroup as never, { row, workbenches: { machines: {} }, onReturnFocus: () => undefined } as never));
  const html = dom.renderToString(element as never);
  assert.match(html, /Motion/);
  assert.doesNotMatch(html, /Read from machine/);
  assert.doesNotMatch(html, /Use machine size/);
});
