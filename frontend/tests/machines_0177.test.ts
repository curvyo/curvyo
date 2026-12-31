// `specs/0177` criteria 17, 20, 21, 41, 44: each profile speaks to its own machine of a connector,
// a profile without one sends nothing, and a removed machine is never replaced by another.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { onWelcomeHeads, type Head, type Seen } from "../src/lib/connectorLogHeads.ts";
import { createLinkStore, type LinkHost } from "../src/lib/connectorLink.ts";
import { connectorMachine, setConnectorMachines, takeMachines, withMachine } from "../src/lib/connectorMachine.ts";
import { type LinkError, type MachineSummary, type StatusMessage, type TestAnswer, errorLine } from "../src/lib/connectorText.ts";
import { type CloudChannel, type CloudGreeting, type ConnectorMessage, cloudEvents, createCloudTransport } from "../src/lib/connectorTransport.ts";

const fixture = "../../curvyo-connector-core/tests/fixtures/messages/machines_two.json";
const machines: MachineSummary[] = JSON.parse(readFileSync(new URL(fixture, import.meta.url), "utf8")).machines;
const [laser, router] = machines;
const status = (name: string, job: string | null = null) =>
  ({ type: "Status", state: { name }, job: job === null ? null : { job_id: job, line: 0, lines: 1 }, position: null, alarm: null }) as unknown as StatusMessage;

/** An open channel to the connector of `machines`. */
function cloud() {
  const handlers = new Set<Parameters<CloudChannel["subscribe"]>[0]>();
  const sent: ConnectorMessage[] = [];
  const push = (message: ConnectorMessage) => [...handlers].forEach((h) => h({ message }));
  const greeting = { connectorName: "Shop", version: "1", protocol: 2, role: "Owner", clientName: "Desk", ownerLabel: null, controllerInfo: null, status: null, machines, statuses: { [laser.id]: status("Ready", "j1"), [router.id]: status("Running", "j2") } } as CloudGreeting;
  const channel: CloudChannel = {
    record: () => ({ name: "Shop", fingerprint: "" }),
    state: () => "ready",
    open: async () => greeting,
    send: (message) => void sent.push(message),
    subscribe: (h) => {
      handlers.add(h);
      return () => void handlers.delete(h);
    },
  };
  const transport = (profileId: string, machine: string | null) =>
    createCloudTransport(profileId, channel, {
      jobMessages: (id) => [JSON.stringify({ type: "SubmitJob", job_id: id })],
      newJobId: () => "j9",
      word: (key) => key,
      fileCheck: () => ({ kind: "plain" }),
      machine: () => machine,
      timers: { set: () => 0, clear: () => undefined },
    });
  return { sent, push, transport };
}

const turn = () => new Promise((r) => setTimeout(r, 0));

test("c20 a Stop through the cloud names its profile's machine and waits for that one's answer", async () => {
  const c = cloud();
  const transport = c.transport("p-laser", laser.id);
  let answer: unknown = null;
  void transport.invoke("connector_command", { command: "stop" }).then((a) => (answer = a));
  await turn();
  assert.deepEqual(c.sent, [{ type: "Stop", machine: laser.id }]);
  c.push({ ...status("Done"), machine: router.id } as unknown as ConnectorMessage);
  await turn();
  assert.equal(answer, null, "the router's status is not the laser's answer");
  c.push({ ...status("Done"), machine: laser.id } as unknown as ConnectorMessage);
  await turn();
  assert.deepEqual(answer, { kind: "done" });
});

test("c21 c41 through the cloud a profile without its machine sends nothing", async () => {
  for (const [machine, kind] of [[null, "noMachinePicked"], ["33333333-3333-4333-8333-333333333333", "machineRemoved"]] as const) {
    const c = cloud();
    const transport = c.transport("p", machine);
    const page = await transport.invoke("connector_send_page_job", { name: "lid" }, new Uint8Array());
    assert.deepEqual(page, { kind: "failed", error: { kind } });
    assert.deepEqual(await transport.invoke("connector_command", { command: "stop" }), { kind: "failed", error: { kind } });
    const tested = await transport.invoke<TestAnswer>("connector_test");
    assert.ok(tested.kind === "connected");
    assert.deepEqual([tested.status, tested.machineError], [null, { kind }]);
    assert.deepEqual(c.sent, []);
  }
});

test("c21 a watched machine that leaves the list ends as removed", async () => {
  const c = cloud();
  const transport = c.transport("p-router", router.id);
  const kinds: unknown[] = [];
  const off = cloudEvents.listen<{ kind: string; error?: LinkError }>("connector-event", ({ payload }) => kinds.push(payload.error?.kind ?? payload.kind));
  await transport.invoke("connector_watch");
  c.push({ ...status("Idle"), machine: laser.id } as unknown as ConnectorMessage);
  c.push({ type: "Machines", machines: [laser] });
  off();
  assert.deepEqual(kinds, ["machines", "machineRemoved"]);
});

test("c20 every connector command of the page names the machine of its profile, an unpicked one none", () => {
  const row = (id: string, machine_id: string | null) => ({ id, connection: { machine_id } });
  assert.deepEqual(setConnectorMachines([row("a", laser.id), row("b", null)]), ["a"]);
  assert.deepEqual(withMachine("connector_command", { profileId: "a", address: "x", command: "stop" }), { machineId: laser.id, profileId: "a", address: "x", command: "stop" });
  assert.equal(withMachine("connector_command", { profileId: "b", address: "x" })?.machineId, null);
  // The local connector's commands name no address: it is this computer's.
  assert.equal(withMachine("connector_local_start", { profileId: "a" })?.machineId, laser.id);
  const other = { profileId: "a" };
  assert.equal(withMachine("connector_unwatch", other), other);
  assert.deepEqual(setConnectorMachines([row("a", router.id), row("b", null)]), ["a"], "a pick is another connection");
  assert.equal(connectorMachine("a"), router.id);
  setConnectorMachines([]);
});

test("c41 c44 a new list goes to the session once, a new pairing before it", () => {
  const calls: unknown[] = [];
  const session = {
    take_only_machine: (id: string, json: string) => calls.push(["take", id, json]) > 0,
    paired_again: (id: string, newKey: boolean, json: string) => void calls.push(["paired", id, newKey, json]),
  };
  const heard = { machines: [laser], pairedAgain: { newKey: true, machines: [laser.id] } };
  const given = new Map<string, unknown>();
  assert.equal(takeMachines(session, ["a"], () => heard, given, 1), true);
  assert.equal(takeMachines(session, ["a"], () => heard, given, 2), false);
  const ids = JSON.stringify([laser.id]);
  assert.deepEqual(calls, [["paired", "a", true, ids], ["take", "a", ids]]);
});

test("c17 c21 c41 the link store shows why a profile has no machine and starts no watcher", async () => {
  const answers: Partial<TestAnswer>[] = [{ status: null, machineError: { kind: "machineRemoved" } }, { status: status("Idle") }];
  const calls: string[] = [];
  const host: LinkHost = {
    invoke: async <T,>(command: string) => {
      calls.push(command);
      return { kind: "connected", controllerInfo: null, connectorName: "Shop", machines, ...answers.shift() } as T;
    },
    listen: async () => () => undefined,
  };
  const store = createLinkStore(host);
  await store.read("a", "shop");
  assert.deepEqual([store.get("a").machineError, store.get("a").status, store.get("a").machines], [{ kind: "machineRemoved" }, null, machines]);
  assert.deepEqual(calls, ["connector_test"]);
  await store.read("a", "shop");
  assert.deepEqual([store.get("a").machineError, calls.at(-1)], [null, "connector_watch"]);
  assert.equal(errorLine({ kind: "machineRemoved" }).text, "Machine removed");
  assert.equal(errorLine({ kind: "noMachinePicked" }).text, "No machine picked");
  assert.equal(errorLine({ kind: "protocolMismatch", connector: 1 }).text, "Update the connector.");
});

test("MM14 each machine's jobs log is compared with its own head; the head of before goes to the only machine", async () => {
  const head = (n: number): Head => ({ n, hash: `h${n}` });
  const all = new Map<string, Seen>();
  const store = { get: (room: string) => all.get(room) ?? null, set: (room: string, seen: Seen) => void all.set(room, seen) };
  const asked: unknown[] = [];
  const deps = {
    since: async (log: "Admin" | "Jobs", n: number, machine?: string) => {
      asked.push([log, n, machine]);
      return [`x n=${n + 1} prev=${"a".repeat(64)}`];
    },
    continues: () => true,
  };
  all.set("r", { heads: { jobs: head(7) }, at: 1 });
  assert.equal(await onWelcomeHeads("r", { machines: { [laser.id]: head(8) } }, 2, store, deps), null);
  assert.deepEqual(asked, [["Jobs", 7, laser.id]]);
  const two = { [laser.id]: head(8), [router.id]: head(1) };
  assert.equal(await onWelcomeHeads("r", { machines: two }, 3, store, deps), null, "a new machine is no change");
  assert.equal((await onWelcomeHeads("r", { machines: { ...two, [router.id]: head(0) } }, 4, store, deps))?.which, "jobs");
  assert.equal(await onWelcomeHeads("r", { machines: { [laser.id]: head(8) } }, 5, store, deps), null, "a removed machine took its log with it");
});
