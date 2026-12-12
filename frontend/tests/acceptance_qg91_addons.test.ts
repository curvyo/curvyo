// `specs/qg91-machine-heads` slice 4 in the front end: the Add-ons section and the Air pump block
// (criteria 34, 35), the Air flow field (36), the add-on lines of the Connection group (43, 44, 54)
// and the pause line of a failed hook (52), and what the session is told at Send (42).

import assert from "node:assert/strict";
import { after, before, test } from "node:test";

import { addonsAnswer, addonsOf, airPumpIds, causeText, kindText, NO_ADDONS, pauseText } from "../src/lib/addonsView.ts";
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

const row = { id: "m1", name: "Ortur LM3", line2: "", builtin: false, used: true, fields: [], connection: null, workAreas: null, tools: null };
const machines = { addons: NO_ADDONS, workbenches: { machines: { set: () => ({}) } }, onReturnFocus: noop, arm: { armed: null, status: "", press: noop, disarm: noop } };

test("34 a machine without an Air pump shows Add-ons with the Add-on control; the decoder reads the pump", async () => {
  const html = await render("/src/components/workbench/AddOnsGroup.tsx", "AddOnsGroup", { row, pump: null, ...machines });
  assert.match(html, /Add-ons/);
  assert.match(html, /aria-label="Add add-on to Ortur LM3"/);
  const pump = { drive: "hook", default_flow: "100", output: "0", hook: "air" };
  const base = { id: "a", name: "A", line2: "", builtin: false, used: false, fields: [], connection: null, work_areas: null, tools: null };
  const view = decodeMachinesView(
    JSON.stringify({
      sections: [{ family: "laser", process: "p", word: "Laser", active: true, notices: [], rows: [{ ...base, addons: { air_pump: pump } }] }],
      follow: null,
    }),
  );
  assert.deepEqual(view?.sections[0].rows[0].addons, { air_pump: pump });
});

test("35 the Air pump block: the word, the Drive strip, Default flow and Output or the Hook line", async () => {
  const controller = await render("/src/components/workbench/AddOnsGroup.tsx", "AddOnsGroup", {
    row,
    pump: { drive: "controller", default_flow: "80", output: "2", hook: "air" },
    ...machines,
  });
  for (const text of ["Air pump", "Controller (analog)", "Connector hook", "Default flow, percent", "aria-label=\"Output\""]) {
    assert.ok(controller.includes(text), text);
  }
  assert.match(controller, /aria-label="Delete air pump"/);
  assert.ok(!controller.includes("Add add-on"), "hidden while the machine has its Air pump");
  const hook = await render("/src/components/workbench/AddOnsGroup.tsx", "AddOnsGroup", {
    row,
    pump: { drive: "hook", default_flow: "100", output: "0", hook: "air" },
    ...machines,
  });
  assert.match(hook, /air<!-- --> · <\/span><span[^>]*>Connect to choose/);
});

test("36 an empty Air flow shows the default and reads Add-on default", async () => {
  const empty = await render("/src/components/panel/AirFlowField.tsx", "AirFlowField", {
    value: null,
    fallback: 80,
    width: 112,
    onCommit: () => "",
    onReturnFocus: noop,
  });
  assert.match(empty, /Air flow/);
  assert.match(empty, /80/);
  assert.match(empty, /Add-on default/);
  const own = await render("/src/components/panel/AirFlowField.tsx", "AirFlowField", {
    value: 0,
    fallback: 80,
    width: 112,
    onCommit: () => "",
    onReturnFocus: noop,
  });
  assert.ok(!own.includes("Add-on default"));
});

test("42 44 the session is told the answer: unknown, predates, or the list", () => {
  assert.equal(addonsAnswer(NO_ADDONS), "");
  assert.equal(addonsAnswer({ ...NO_ADDONS, unsupported: true }), "predates");
  const slot = addonsOf({ type: "Addons", addons: [{ id: "air", kind: "air-pump", flow: true, usable: true }] });
  assert.equal(addonsAnswer(slot), '[{"id":"air","kind":"air-pump","flow":true,"usable":true}]');
  assert.deepEqual(airPumpIds(slot), ["air"]);
});

test("43 54 the Connection group's words: kind, cause, job-end failure", () => {
  assert.equal(kindText({ id: "air", kind: "air-pump", flow: true, usable: true }), "Air pump, flow");
  assert.equal(kindText({ id: "fan", kind: "air-pump", flow: false, usable: true }), "Air pump, on/off");
  assert.equal(causeText("missing"), "Hook missing");
  assert.equal(causeText("not-root-owned"), "Not owned by root");
  assert.equal(causeText("timed out"), "Timed out");
  assert.equal(causeText("exit 3"), "exit 3");
  const failed = addonsOf({ type: "Addons", addons: [], end_failed: { id: "air", cause: "exit 1" } });
  assert.deepEqual(failed.endFailed, { id: "air", cause: "exit 1" });
});

test("52 the pause line names the hook's cause", () => {
  assert.equal(pauseText({ id: "air", cause: "exit 1" }), "Paused: Air pump hook failed (exit 1)");
  assert.equal(pauseText({ id: "air", cause: "timed out" }), "Paused: Air pump hook timed out");
});
