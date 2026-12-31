// `specs/0177` criteria 29, 52, 61, written from the specification: the machine rows of a
// connector as they are drawn, for every state a machine can be in. Words and rules come from the
// built wasm module (`npm run build:wasm`).
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { after, before, test } from "node:test";

const WASM = new URL("../src/wasm-bindings/curvyo_editor_wasm_bg.wasm", import.meta.url);
const skip = existsSync(WASM) ? false : "needs npm run build:wasm";

type Module = Record<string, unknown>;
let server: { ssrLoadModule(url: string): Promise<Module>; close(): Promise<void> };

before(async () => {
  if (skip) return;
  (globalThis as { window?: unknown }).window ??= { addEventListener: () => undefined, removeEventListener: () => undefined };
  const { createServer } = await import("vite");
  server = (await createServer({
    configFile: new URL("../vite.config.ts", import.meta.url).pathname,
    server: { middlewareMode: true },
    appType: "custom",
    logLevel: "silent",
  })) as unknown as typeof server;
  const bindings = await server.ssrLoadModule("/src/wasm-bindings/curvyo_editor_wasm.js");
  (bindings.initSync as (o: { module: BufferSource }) => unknown)({ module: readFileSync(WASM) });
});

after(async () => {
  await server?.close();
});

const machine = (name: string, state: string, more: object = {}) => ({
  id: `00000000-0000-4000-8000-${name.padStart(12, "0")}`,
  name,
  kind: "fake",
  state: { name: state },
  waiting: 0,
  ...more,
});

async function drawn(machines: object[], facts: object, profiles: { machineId: string | null }[] = []): Promise<string> {
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const { ConnectorMachines } = await server.ssrLoadModule("/src/components/workbench/ConnectorMachines.tsx");
  const { TooltipProvider } = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const props = {
    connector: "Shop",
    listKey: "k",
    place: "here",
    machines,
    facts: { owner: true, browser: false, cloud: false, reachable: true, ...facts },
    profiles: profiles.map((p, i) => ({ id: `p${i}`, name: "Mine", address: "shop", room: "", ...p })),
    acts: { arm: { armed: null, status: "", press: () => undefined, disarm: () => undefined }, families: ["laser", "cnc", "plotter"], addMine: () => undefined },
    onAddMine: () => undefined,
  };
  return renderToStaticMarkup(createElement(TooltipProvider as never, null, createElement(ConnectorMachines as never, props)));
}

const count = (html: string, text: string) => html.split(text).length - 1;

test("c29 every state the criterion names greys the trash with its cause", { skip }, async () => {
  const job = "A job is running on this machine";
  const moving = "The machine is moving";
  const states: [string, string][] = [
    ["Receiving", job], ["Ready", job], ["Running", job], ["Paused", job], ["AwaitingLocalStart", job],
    ["Homing", moving], ["Jogging", moving], ["Framing", moving], ["Focusing", moving], ["Pulsing", moving],
  ];
  for (const [state, cause] of states) {
    const html = await drawn([machine("1", state)], {});
    assert.ok(html.includes(`aria-description="${cause}"`), state);
  }
  for (const state of ["Idle", "Alarm", "NoController"]) {
    const html = await drawn([machine("1", state)], {});
    assert.equal(count(html, job) + count(html, moving), 0, state);
  }
});

test("c61 the button is absent on a one-machine connector a profile without an id is set to, and back without it", { skip }, async () => {
  const only = machine("1", "Idle");
  const button = 'aria-label="Add 1 to my machines"';
  assert.ok((await drawn([only], {})).includes(button));
  assert.ok(!(await drawn([only], {}, [{ machineId: null }])).includes(button));
  // With two machines a profile without an id holds neither.
  const two = [only, machine("2", "Idle")];
  assert.equal(count(await drawn(two, {}, [{ machineId: null }]), "to my machines\""), 2);
  // Over the cloud and in the browser too (Proposal of criterion 61).
  for (const facts of [{ cloud: true }, { browser: true }]) {
    assert.ok((await drawn([only], facts)).includes(button), JSON.stringify(facts));
  }
});

test("c52 a member reads who can change the setup, whatever the states", { skip }, async () => {
  const html = await drawn([machine("1", "Running"), machine("2", "Idle")], { owner: false });
  assert.ok(html.includes("Only an owner changes the connector setup."));
  assert.ok(!html.includes('aria-label="Remove ') && !html.includes('aria-label="Add machine to '));
});
