// `specs/0177` slice 2, the page's part: a connector's machines are added, renamed and removed in
// its list, the form applies on both computers, and what a stopped connector keeps as a draft.
// Rows, causes and words come from the built wasm module (`npm run build:wasm`).
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { after, before, test } from "node:test";

import { afterStart, draftedForm, movedDraft, NO_DRAFTS, startDrafts, withDraft, withoutMachine } from "../src/lib/connectorDraft.ts";
import { DEFAULT_FORM, type Form, portBefore, portRows, programForm } from "../src/lib/connectorLaunch.ts";
import { addressFacts, enrolledList, forgetArmedName, type ListFacts, mineFacts } from "../src/lib/connectorListRows.ts";
import { applyCause, type ListedMachine } from "../src/lib/connectorSetup.ts";

const WASM = new URL("../src/wasm-bindings/curvyo_editor_wasm_bg.wasm", import.meta.url);
const skip = existsSync(WASM) ? false : "needs npm run build:wasm";
const source = (rel: string) => readFileSync(new URL(`../src/${rel}`, import.meta.url), "utf8");
const fixture = "../../curvyo-connector-core/tests/fixtures/messages/machines_two.json";
const [one, two]: ListedMachine[] = JSON.parse(readFileSync(new URL(fixture, import.meta.url), "utf8")).machines;
const idle = (m: ListedMachine): ListedMachine => ({ ...m, state: { name: "Idle" } as never, fixed: false, waiting: 0 });
const laser = idle(one);
const router = idle(two);

type Module = Record<string, unknown>;
let server: { ssrLoadModule(url: string): Promise<Module>; close(): Promise<void> };
let wasm: Record<string, (...args: never[]) => string>;

before(async () => {
  if (skip) return;
  // The host module asks the page which window it is.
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
  wasm = bindings as typeof wasm;
});

after(async () => {
  await server?.close();
});

const OWNER: ListFacts = { owner: true, browser: false, cloud: false, reachable: true };
const FAMILIES = ["laser", "cnc", "plotter"];

/** The open row's machines as the page draws them. */
async function drawn(machines: ListedMachine[], facts: ListFacts, more: { armed?: string; bound?: string[]; families?: string[] } = {}): Promise<string> {
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const { ConnectorMachines } = await server.ssrLoadModule("/src/components/workbench/ConnectorMachines.tsx");
  const { TooltipProvider } = await server.ssrLoadModule("/src/components/ui/tooltip.tsx");
  const profiles = (more.bound ?? []).map((machineId) => ({ id: `p-${machineId}`, name: "Mine", address: "shop", machineId, room: "" }));
  const props = {
    connector: "Workshop PC",
    listKey: "k",
    place: "here",
    machines,
    facts,
    profiles,
    acts: { arm: { armed: more.armed ?? null, status: "", press: () => undefined, disarm: () => undefined }, families: more.families ?? FAMILIES, addMine: () => undefined },
    onAddMine: () => undefined,
  };
  return renderToStaticMarkup(createElement(TooltipProvider as never, null, createElement(ConnectorMachines as never, props)));
}

const ADD = 'aria-label="Add machine to Workshop PC"';

test("c4 c30 no machine offers Add machine and draws no row", { skip }, async () => {
  const html = await drawn([], OWNER);
  assert.ok(html.includes(ADD));
  assert.ok(!html.includes("<li"));
});

test("c25 c52 a member gets neither Add, Rename nor Remove, and is told who can", { skip }, async () => {
  const member = await drawn([laser, router], { ...OWNER, owner: false });
  assert.ok(!member.includes(ADD) && !member.includes("Remove "));
  assert.ok(member.includes("Only an owner changes the connector setup."));
  const browser = await drawn([laser, router], { ...OWNER, browser: true });
  assert.ok(!browser.includes(ADD) && !browser.includes("Remove ") && !browser.includes("Only an owner"));
  const cloud = await drawn([laser], { ...OWNER, cloud: true });
  assert.equal(cloud.split('aria-description="Use the local network for this"').length - 1, 3, "the row, its trash and the button");
});

test("c26 the new machine's name is free, or the profile's", { skip }, () => {
  const free = (wanted: string, others: string[]) => wasm.connector_machine_free_name(wanted as never, JSON.stringify(others) as never);
  assert.equal(free("", []), "Machine 1");
  assert.equal(free("", ["Machine 1", "Router"]), "Machine 2");
  assert.equal(free("Router", ["router"]), "Router 2");
});

test("c27 rename keeps the id and refuses a taken name", { skip }, () => {
  const fault = (name: string) => wasm.connector_machine_name_fault(name as never, JSON.stringify(["Router"]) as never);
  assert.deepEqual([fault("router"), fault(""), fault("Mill")], ["Another machine has this name", "1 to 64 characters", ""]);
  // Sent is the id with the new name, and the name it had only for a file without ids.
  assert.match(source("hooks/useMachineListEdit.ts"), /\{ act: "rename", id: machine\.id \|\| null, from: machine\.name, to: name \}/);
});

test("c28 a second press removes: the armed row is red and says what goes with it", { skip }, async () => {
  assert.ok((await drawn([laser, router], OWNER)).includes(`aria-label="Remove ${router.name}"`));
  const armed = await drawn([laser, router], OWNER, { armed: `connector-machine:k:${router.id}` });
  assert.ok(armed.includes(`aria-label="Press again to remove ${router.name}. Its job list and job log go too."`));
  assert.ok(armed.includes(`aria-label="Remove ${laser.name}"`), "the other row is not armed");
  assert.equal(armed.split("bg-[var(--destructive-soft)]").length - 1, 1);
});

test("c29 c54 a machine with a job keeps its trash greyed, a fixed one shows a lock", { skip }, async () => {
  const busy = { ...laser, state: { name: "Running", progress: 0.4 } as never };
  const html = await drawn([busy, { ...router, fixed: true }], OWNER);
  assert.equal(html.split('aria-description="A job is running on this machine"').length - 1, 2, "the row and its trash");
  assert.ok(html.includes("Fixed to this machine at the connector") && !html.includes(`Remove ${router.name}`));
  assert.ok((await drawn([{ ...laser, waiting: 1 }], OWNER)).includes("Jobs are waiting on this machine"));
});

test("c53 c52 this computer's stopped connector takes an edit, a lost one does not", () => {
  const local = (kind: string) => ({ status: { kind }, listed: [], name: "Shop" }) as never;
  const link = (role: string | null, live: boolean) => ({ session: role === null ? null : { role }, live }) as never;
  assert.deepEqual(addressFacts(link(null, false), local("notRunning")), OWNER);
  assert.deepEqual(addressFacts(link(null, false), local("ownerNeeded")), { ...OWNER, owner: null });
  assert.deepEqual(addressFacts(link("Member", true), local("ownerNeeded")), { ...OWNER, owner: false });
  assert.deepEqual(addressFacts(link("Owner", false), null), { ...OWNER, reachable: false });
});

test("c53 an enrolled connector of this computer keeps its editable list while it is stopped", () => {
  const twin = { entry: { session: null, live: false, machines: [laser] }, local: { status: { kind: "notRunning" }, listed: [router], name: "Shop" } } as never;
  const row = { state: "offline", machines: null, role: "Owner" } as never;
  assert.deepEqual(enrolledList(row, twin, false), { machines: [router], facts: OWNER, byAddress: true });
  assert.equal(enrolledList(row, null, false), null);
  // An edit over the address shows at once: that way's list is the one drawn.
  const live = { entry: { session: { role: "Owner" }, live: true, machines: [laser, router] }, local: null } as never;
  assert.equal(enrolledList({ state: "ready", machines: [laser], role: "Owner" } as never, live, false)?.machines.length, 2);
  assert.equal(enrolledList({ state: "ready", machines: [laser], role: "Owner" } as never, null, false)?.facts.cloud, true);
});

test("c61 Add to my machines shows only for a machine that is not mine, also for a member", { skip }, async () => {
  const button = (m: ListedMachine) => `aria-label="Add ${m.name} to my machines"`;
  const html = await drawn([laser, router], { ...OWNER, owner: false }, { bound: [laser.id] });
  assert.ok(html.includes(button(router)) && !html.includes(button(laser)));
  assert.ok(!(await drawn([laser, router], OWNER, { families: [] })).includes("to my machines"));
  assert.deepEqual(mineFacts([{ id: "a", name: "a", address: "", machineId: null, room: "" }], FAMILIES), { bound: [], open: true, families: FAMILIES });
});

test("c62 the machine made opens in the list with the focus on its name", () => {
  const tab = source("components/workbench/MachinesTab.tsx");
  assert.match(tab, /addConnectorMachine\(machine, address\);[\s\S]{0,200}requestRow\(id\);\s*keep\(withRow\(open, id, true\)\)/);
});

const base: Form = { ...DEFAULT_FORM, controller: "serial", port: "/dev/ttyUSB0" };

test("c49 a Start writes every complete draft, an incomplete one stays", () => {
  let drafts = withDraft(NO_DRAFTS, laser.id, { ...base, baud: 9600, logLevel: "debug" }, base);
  drafts = withDraft(drafts, router.id, { ...draftedForm(base, drafts, router.id), controller: "network", host: "" }, base);
  assert.equal(draftedForm(base, drafts, router.id).logLevel, "debug", "the connector's rows are one draft");
  const listed = [laser, router];
  const shown = draftedForm(base, drafts, null);
  const [[id, settings], ...rest] = startDrafts(drafts, shown, router.id, listed);
  assert.deepEqual([id, rest.length], [laser.id, 0]);
  assert.ok(JSON.stringify(settings).includes("9600"));
  assert.deepEqual(startDrafts(drafts, shown, laser.id, listed), [], "no host yet");
  assert.deepEqual(Object.keys(afterStart(drafts, laser.id, []).machines), [router.id]);
  assert.deepEqual(Object.keys(withoutMachine(drafts, laser.id).machines), [router.id]);
});

test("c50 another pick keeps the connector's typed rows and drops the machine's", () => {
  const other: Form = { ...base, port: "/dev/ttyACM0" };
  const moved = movedDraft({ ...base, listenPort: 7450, baud: 9600 }, base, other);
  assert.deepEqual([moved.listenPort, moved.port, moved.baud], [7450, "/dev/ttyACM0", base.baud]);
});

test("c15 c48 a port another machine uses stays in the list, greyed with its name", () => {
  const usedBy = { port: (path: string) => (path === "/dev/ttyUSB1" ? "Used by Router" : ""), network: () => "" };
  const rows = portRows(["/dev/ttyUSB0", "/dev/ttyUSB1"], base, usedBy);
  const row = rows.find((r) => r.id.includes("ttyUSB1"));
  assert.deepEqual([row?.status, row?.disabled], ["Used by Router", true]);
});

test("c58 the machine's cause greys Apply after a lost link and before a wrong row", { skip }, () => {
  const wait = "A job is running on this machine";
  assert.equal(applyCause({ issue: "serialPort", wait, linkLost: false }), wait);
  assert.equal(applyCause({ issue: null, wait, linkLost: true }), "Not connected");
});

test("c59 the addresses that move at a Start are those of the port before", () => {
  assert.equal(portBefore("127.0.0.1:7345", 7450, 7450), 7345);
  assert.equal(portBefore("127.0.0.1:7450", 7450, 7450), 0);
  assert.equal(portBefore("laser.local", 7345, 7450), 7345);
  const rows = source("components/workbench/ConnectorProgramRows.tsx");
  assert.equal(rows.split("{nextStart ? APPLIES_AT_NEXT_START").length - 1, 1, "one line, under the connector's rows");
});

test("c60 the Copy form is the browser's only", () => {
  assert.equal(programForm(true, "laser.local"), null);
  assert.equal(programForm(false, "laser.local"), "copy");
});

test("c40 Forget pairing says how many machines need a new code", () => {
  assert.equal(forgetArmedName("Workshop PC", 2), "Press again to forget the pairing with Workshop PC. 2 machines need a new code; a running job goes on.");
  assert.match(forgetArmedName("Workshop PC", 1), /1 machine needs a new code/);
});
