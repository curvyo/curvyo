// The UX review of `specs/0177` in the running app: the close check follows its jobs, a footer that
// is not the first reader gets a watcher, one poll of this computer's connector, the list after a
// Start, and what the picks and the add form show. Markup comes from the built wasm module.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { after, before, test } from "node:test";

import type { RunningJob } from "../src/lib/connectorJobs.ts";
import { DEFAULT_FORM, FAKE_NAME, type LocalView, controllerFull, formOf, hostOf, startCause } from "../src/lib/connectorLaunch.ts";
import { type LinkHost, createLinkStore } from "../src/lib/connectorLink.ts";
import { machinesOf } from "../src/lib/connectorListRows.ts";
import type { MachineSummary } from "../src/lib/connectorText.ts";
import { createJobFollower } from "../src/lib/localJobFollower.ts";
import { createLocalStatus } from "../src/lib/localStatus.ts";
import { machinePickName } from "../src/lib/machineRows.ts";

const WASM = new URL("../src/wasm-bindings/curvyo_editor_wasm_bg.wasm", import.meta.url);
const skip = existsSync(WASM) ? false : "needs npm run build:wasm";
const source = (rel: string) => readFileSync(new URL(`../src/${rel}`, import.meta.url), "utf8");
const fixture = "../../curvyo-connector-core/tests/fixtures/messages/machines_two.json";
const [laser, router]: MachineSummary[] = JSON.parse(readFileSync(new URL(fixture, import.meta.url), "utf8")).machines;
const HERE = "127.0.0.1:7447";
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
const at = (machine: MachineSummary, name: string) => ({ ...machine, state: { name } }) as MachineSummary;
const status = (name: string) => ({ type: "Status", state: { name }, job: null, position: null, alarm: null });

/** A connector of this computer with two machines, as the page's store hears it. */
function shop(first: MachineSummary[]) {
  let machines = first;
  let push: (payload: unknown) => void = () => undefined;
  const calls: string[] = [];
  const host = {
    invoke: async (command: string) => {
      calls.push(command);
      if (command === "connector_pairing") return { kind: "paired", connectorName: "Shop", fingerprint: "AA" };
      if (command === "connector_test") return { kind: "connected", controllerInfo: null, connectorName: "Shop", status: status("Running"), machines };
      return undefined;
    },
    listen: async (_: string, handler: (e: { payload: unknown }) => void) => {
      push = (payload) => handler({ payload });
      return () => undefined;
    },
  } as unknown as LinkHost;
  return {
    store: createLinkStore(host),
    calls,
    hear: (next: MachineSummary[]) => {
      machines = next;
      push({ profileId: "p", kind: "machines", machines });
    },
    lose: () => push({ profileId: "p", kind: "lost" }),
  };
}

function follow(rig: ReturnType<typeof shop>, sendStop: (job: RunningJob) => Promise<boolean>, runs = true) {
  const follower = createJobFollower({ store: rig.store, runsHere: async () => runs, sendStop, pause: flush });
  rig.store.subscribe(follower.update);
  return follower;
}

test("1: the jobs are still followed after the last tab that read them closed, and Stop all stops each", async () => {
  const rig = shop([at(laser, "Running"), at(router, "Paused")]);
  const sent: (string | null)[] = [];
  const follower = follow(rig, async (job) => {
    // The first Stop of the router does not reach the connector.
    const again = sent.includes(job.machineId);
    sent.push(job.machineId);
    if (job.machineId === router.id && !again) return false;
    rig.hear(sent.filter((id) => id === router.id).length > 1 ? [at(laser, "Idle"), at(router, "Idle")] : [at(laser, "Idle"), at(router, "Paused")]);
    return true;
  });
  const release = rig.store.acquire("p", HERE, true);
  await flush();
  // The File tab comes to the front for the unsaved check: no tab reads the connector any more.
  release();
  assert.equal(rig.calls.includes("connector_unwatch"), false);
  assert.deepEqual(follower.jobs().map((job) => job.name), [laser.name, router.name]);
  assert.equal(await follower.stop(5000), true);
  assert.deepEqual(sent, [laser.id, router.id, router.id]);
  assert.equal(rig.calls.at(-1), "connector_unwatch", "nothing is followed any more");
});

test("1: a lost connection is no stopped job; an ended connector is", async () => {
  for (const runs of [true, false]) {
    const rig = shop([at(laser, "Running"), at(router, "Idle")]);
    const follower = follow(rig, async () => true, runs);
    rig.store.acquire("p", HERE, true);
    await flush();
    rig.lose();
    assert.equal(follower.jobs().length, 1);
    assert.equal(await follower.stop(300), false);
    await follower.look();
    assert.equal(follower.jobs().length, runs ? 1 : 0);
  }
});

test("2: a bootstrapping reader that comes second reads the status and starts the watcher", async () => {
  const rig = shop([laser]);
  rig.store.acquire("p", HERE, false);
  rig.store.acquire("p", HERE, true);
  rig.store.acquire("p", HERE, true);
  await flush();
  assert.equal(rig.store.get("p").status?.state.name, "Running");
  assert.equal(rig.calls.filter((c) => c === "connector_watch").length, 1);
});

test("2: another address is read although a reader of the first one stays", async () => {
  const rig = shop([laser]);
  rig.store.acquire("p", HERE, true);
  await flush();
  const tests = () => rig.calls.filter((c) => c === "connector_test").length;
  assert.equal(tests(), 1);
  rig.store.acquire("p", "shop:7447", true);
  await flush();
  assert.equal(tests(), 2);
});

test("2: a send to a connector nothing follows yet gets its watcher", async () => {
  const calls: string[] = [];
  const accepted = createLinkStore({
    invoke: async (command: string) => {
      calls.push(command);
      if (command === "connector_send_page_job") return { kind: "resolved", jobId: "j", resolution: { kind: "accepted" }, start: { kind: "started" } };
      if (command === "connector_test") return { kind: "connected", controllerInfo: null, connectorName: "Shop", status: status("Running"), machines: [laser] };
      return undefined;
    },
    listen: async () => () => undefined,
  } as unknown as LinkHost);
  const leave = accepted.acquire("p", HERE, false);
  await accepted.sendPage("p", HERE, { token: 1, name: "Job", bytes: new Uint8Array(1), start: true }, () => undefined);
  await flush();
  assert.equal(accepted.get("p").status?.state.name, "Running");
  const watches = () => calls.filter((c) => c === "connector_watch").length;
  assert.equal(watches(), 1);
  // The last reader left and one came back: what was live has no watcher any more.
  leave();
  accepted.acquire("p", HERE, false);
  for (const token of [2, 3]) {
    await accepted.sendPage("p", HERE, { token, name: "Job", bytes: new Uint8Array(1), start: true }, () => undefined);
    await flush();
  }
  assert.equal(watches(), 2, "read once more, then followed");
});

const view = (kind: string, listed: unknown[] = []) => ({ status: { kind }, text: kind, listed }) as unknown as LocalView;

test("3: every place that shows this computer's connector shares one question at a time", async () => {
  let asked = 0;
  let now = 0;
  let answer: (v: LocalView) => void = () => undefined;
  const store = createLocalStatus(() => ((asked += 1), new Promise((resolve) => (answer = resolve))), () => now);
  const three = [store.read(), store.read(), store.read()];
  assert.equal(asked, 1);
  answer(view("running"));
  assert.deepEqual((await Promise.all(three)).map((v) => v?.status.kind), ["running", "running", "running"]);
  await store.read();
  assert.equal(asked, 1, "a fresh answer serves the next poll");
  now = 5000;
  // A Start answers while an older question is on its way: that one no longer counts.
  const old = store.read();
  store.put(view("running"));
  answer(view("notRunning"));
  assert.equal((await old)?.status.kind, "running");
  assert.equal(asked, 2);
  const again = store.readAgain();
  assert.equal(asked, 3, "after a change it is asked anew");
  answer(view("notRunning"));
  assert.equal((await again)?.status.kind, "notRunning");
  assert.match(source("hooks/useLocalConnector.ts"), /localStatus\.read\(\)/);
  assert.doesNotMatch(source("hooks/useLocalConnector.ts"), /"connector_local_status"/);
});

test("4 5: the focus waits for rows without inert, and a pick finds its own profile's button", () => {
  assert.match(source("components/workbench/ConnectorSetup.tsx"), /onDone=\{\(\) => setSettled\(\(n\) => n \+ 1\)\}/);
  assert.notEqual(machinePickName("a"), machinePickName("b"));
  for (const file of ["ConnectorMachinePick", "ConnectorGroup"]) {
    assert.match(source(`components/workbench/${file}.tsx`), /machinePickName\(profileId/);
  }
});

test("6: a Mill on the fake controller comes back as a Mill", () => {
  const mill = { ...DEFAULT_FORM, controller: "fake" as const, machineKind: "mill" as const };
  assert.equal(formOf(hostOf(mill)!).machineKind, "mill");
});

test("7: after a Start the list is the file's, not the one of the connection before", () => {
  const entry = { session: null, live: false, machines: [at(laser, "Idle")] };
  assert.deepEqual(machinesOf({ entry, local: view("running", [router]) } as never), [router]);
  assert.deepEqual(machinesOf({ entry: { ...entry, live: true }, local: view("running", [router]) } as never), entry.machines);
  assert.match(source("components/workbench/ConnectorAddressRow.tsx"), /entry\.reading \|\| \(local !== null && entry\.machines !== null && entry\.readError === null\)\) return plain\("Connecting\.\.\."\)/);
});

test("11: a connector with one machine starts closed, also while that machine is nobody's yet", () => {
  assert.doesNotMatch(source("hooks/useOpenRows.ts"), /addable/);
  assert.match(source("hooks/useOpenRows.ts"), /c\.count !== 1 && !seenKeys/);
});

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

async function drawn(file: string, name: string, props: object): Promise<string> {
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const module = await server.ssrLoadModule(file);
  const { TooltipProvider } = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  return renderToStaticMarkup(createElement(TooltipProvider as never, null, createElement(module[name] as never, props)));
}

test("9 10: a held Machine pick is greyed with its cause; a long label is cut, its name whole", { skip }, async () => {
  const label = "Machine: The long arm router beside the window";
  const props = {
    view: { shown: true, label, removed: false, unbound: false, rows: [{ id: "a", name: "A", detail: "Mill", selected: true }] },
    profileId: "p",
    profile: "Mine",
    connector: "Shop",
    add: null,
    onPick: () => undefined,
  };
  const pick = (held: boolean) => drawn("/src/components/workbench/ConnectorMachinePick.tsx", "ConnectorMachinePick", { ...props, held });
  const held = await pick(true);
  assert.match(held, /aria-disabled="true"/);
  assert.match(held, /aria-description="A job is running"/);
  assert.doesNotMatch(held, / title=| disabled=/);
  const free = await pick(false);
  assert.doesNotMatch(free, /aria-disabled="true"|A job is running/);
  assert.ok(free.includes(`<span class="min-w-0 truncate">${label}</span>`));

  const port = "/dev/serial/by-id/usb-1a86_USB_Serial-if00-port0";
  const form = { ...DEFAULT_FORM, controller: "serial" as const, port };
  const controller = await drawn("/src/components/workbench/ControllerPick.tsx", "ControllerPick", {
    form, onForm: () => undefined, ports: [], usedBy: { port: () => "", network: () => "" }, onRefused: () => undefined, detect: () => undefined, detectButton: null,
  });
  assert.ok(controller.includes(`aria-label="Controller: ${port}"`));
  assert.equal(controllerFull({ ...form, controller: "fake" }), FAKE_NAME);
  assert.doesNotMatch(source("components/workbench/ConnectorMachineList.tsx"), /title=\{row\.name\}/);
});

test("12: the add form says a refusal in its flow and names a device in use as the cause", () => {
  assert.equal(startCause("used"), "Used by another machine");
  assert.match(source("components/workbench/ConnectorProgramRows.tsx"), /onRefused\("used", used !== ""\)/);
  assert.match(source("components/workbench/ControllerPick.tsx"), /onTaken=\{\(taken\) => onRefused\("used", taken\)\}/);
  assert.match(source("components/workbench/MachineAddForm.tsx"), /<MessageInFlow\.Provider value>/);
});
