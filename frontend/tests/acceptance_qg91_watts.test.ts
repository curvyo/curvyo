// `specs/qg91-machine-heads` slices 2 and 3 in the front end: the watts line under Power
// (criterion 13), the mismatch check with its acting button (criteria 18 to 20), the Materials
// tab's "for 40 W" (criterion 17) and the head's Spot size line (criterion 26).

import assert from "node:assert/strict";
import { after, before, test } from "node:test";

import { wattsLine, wattsText } from "../src/lib/headWatts.ts";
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

const noop = () => undefined;

async function render(module: string, name: string, props: Record<string, unknown>): Promise<string> {
  const react = await import("react");
  const dom = await import("react-dom/server");
  const tooltip = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const loaded = await server.ssrLoadModule(module);
  const element = react.createElement(tooltip.TooltipProvider as never, null, react.createElement(loaded[name] as never, props));
  return dom.renderToString(element as never);
}

test("13 the watts line is power x head watts in tenths, as typed, absent without head watts or power", () => {
  assert.equal(wattsLine(40, 40), "16 W of 40 W");
  assert.equal(wattsLine(25, 10), "2.5 W of 10 W");
  assert.equal(wattsLine(100, 1000), "1,000 W of 1,000 W");
  assert.equal(wattsLine(33.3, 10), "3.3 W of 10 W");
  assert.equal(wattsLine(12.5, 10.5), "1.3 W of 10.5 W", "1.3125 rounds to 1.3");
  assert.equal(wattsLine(40, undefined), null);
  assert.equal(wattsLine(40, null), null);
  assert.equal(wattsLine(null, 40), null, "a mixed Power shows none");
  assert.equal(wattsText(10000), "1,000");
});

test("13 the Power field shows the watts line under it and names it in its description", async () => {
  const html = await render("/src/components/panel/SettingsNumberFields.tsx", "SettingsNumberFields", {
    numbers: { powerPct: 40, speedMmMin: 6000, passes: 1 },
    maxSpeed: 6000,
    nameOf: (field: string) => field,
    onCommit: () => "",
    onReturnFocus: noop,
    headW: 40,
  });
  assert.match(html, />16 W of 40 W</);
  const id = /<span id="([^"]+)"[^>]*>16 W of 40 W/.exec(html)?.[1];
  assert.ok(id, "the line has an id");
  assert.match(html, new RegExp(`aria-describedby="${id}"`), "Power names it");
  const none = await render("/src/components/panel/SettingsNumberFields.tsx", "SettingsNumberFields", {
    numbers: { powerPct: 40, speedMmMin: 6000, passes: 1 },
    maxSpeed: 6000,
    nameOf: (field: string) => field,
    onCommit: () => "",
    onReturnFocus: noop,
  });
  assert.doesNotMatch(none, / W of /, "no head watts, no line");
});

const mismatch = {
  severity: "warn",
  text: "Cut 1: set for 10 W, head is 40 W.",
  before: "",
  button: "Cut 1",
  after: ": set for 10 W, head is 40 W.",
  count: 1,
  target: { kind: "operations", ids: [{ peer: "1", counter: 4 }], focus: null },
  action: { label: "Scale power", operations: [{ peer: "1", counter: 4 }] },
};

test("18 19 a mismatch line is a warn with the operation's button and a trailing Scale power", async () => {
  const plain = { ...mismatch, action: undefined };
  const html = await render("/src/components/panel/OutputChecks.tsx", "OutputChecks", {
    checks: [{ ...plain, action: null }, { ...mismatch, action: { label: "Scale power", operations: [] } }],
    onPress: noop,
    onAction: () => true,
  });
  assert.equal([...html.matchAll(/data-check-action/g)].length, 1, "only the acting line has it");
  assert.match(html, />Cut 1<\/button>: set for 10 W, head is 40 W\.(<!-- -->)? <button[^>]*data-check-action[^>]*>Scale power<\/button>/);
  assert.match(html, /lucide-triangle-alert/);
});

test("20 the folded line reads Scale all", async () => {
  const html = await render("/src/components/panel/OutputChecks.tsx", "OutputChecks", {
    checks: [
      {
        ...mismatch,
        text: "12 operations: set for other watts, head is 40 W.",
        button: "12 operations",
        after: ": set for other watts, head is 40 W.",
        count: 12,
        action: { label: "Scale all", operations: [] },
      },
    ],
    onPress: noop,
    onAction: () => true,
  });
  assert.match(html, />12 operations<\/button>: set for other watts, head is 40 W\.(<!-- -->)? <button[^>]*>Scale all<\/button>/);
});

test("17 a material set shows the watts it was saved for after its kind word", async () => {
  const set = {
    kind: "cut",
    numbers: { powerPct: 60, speedMmMin: 1950, passes: 1 },
    intervalMm: null,
    source: "Test K7Q2M",
    otherPicks: [],
    forWatts: "for 40 W",
  };
  const { setHeadingName } = await server.ssrLoadModule("/src/lib/materialRows.ts");
  assert.equal((setHeadingName as (s: unknown, l: string) => string)(set, "Ortur LM3"), "Cut set of Ortur LM3, Test K7Q2M, for 40 W");
});

test("26 a head has a Spot size line after Max feed; the decoder reads the spot", async () => {
  const heads = { machine_feed: "24000", rows: [{ id: "h3", name: "Laser 10 W", power: "10", max_feed: "", spot: "0.08" }] };
  const row = { id: "m1", name: "Ortur LM3", line2: "", builtin: false, used: true, fields: [], connection: null, workAreas: null, tools: null, heads };
  const html = await render("/src/components/workbench/HeadsGroup.tsx", "HeadsGroup", {
    row,
    heads,
    workbenches: { machines: { addHead: () => true, set: () => ({}) } },
    onReturnFocus: noop,
    arm: { armed: null, status: "", press: noop, disarm: noop },
  });
  assert.match(html, /aria-label="Spot size, millimetres"[^>]*value="0.08"/);
  assert.ok(html.indexOf("Max feed, millimetres per minute") < html.indexOf("Spot size, millimetres"));
  const base = { id: "a", name: "A", line2: "", builtin: false, used: false, fields: [], connection: null, work_areas: null, tools: null };
  const view = decodeMachinesView(
    JSON.stringify({
      sections: [{ family: "laser", process: "p", word: "Laser", active: true, notices: [], rows: [{ ...base, heads }] }],
      follow: null,
    }),
  );
  assert.equal(view?.sections[0].rows[0].heads?.rows[0].spot, "0.08");
});
