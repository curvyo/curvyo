// `specs/yccg-cloud` plan D3.2 (adrs.md §d.2.12; criteria 69, 84, 92): the cloud transport answers
// the link store's host calls in the host's shapes through a channel, carries only the job path,
// and the path rule picks the LAN only on the desktop with a LAN pairing of the same connector.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  type CloudChannel,
  type CloudGreeting,
  type CloudState,
  type ConnectorMessage,
  choosePath,
  cloudCommand,
  cloudEvents,
  createCloudTransport,
  hostTransport,
  routingHost,
  sameConnector,
} from "../src/lib/connectorTransport.ts";
import { type LinkHost, createLinkStore } from "../src/lib/connectorLink.ts";
import type { StatusMessage } from "../src/lib/connectorText.ts";

const idle: StatusMessage = { type: "Status", state: { name: "Idle" }, job: null, position: null, alarm: null };
const ready = (jobId: string): StatusMessage => ({
  type: "Status",
  state: { name: "Ready" },
  job: { job_id: jobId, line: 0, lines: 3, elapsed_ms: 0 },
  position: null,
  alarm: null,
});

/** A channel whose connector answers by `reply`. */
function fakeChannel(reply: (message: ConnectorMessage, channel: Fake) => void, opens: CloudState | null = null) {
  const handlers = new Set<(event: { message: ConnectorMessage } | { state: CloudState }) => void>();
  const fake = {
    sent: [] as { message: ConnectorMessage; priority: boolean }[],
    current: "connecting" as CloudState,
    push(message: ConnectorMessage) {
      handlers.forEach((h) => h({ message }));
    },
    setState(state: CloudState) {
      fake.current = state;
      handlers.forEach((h) => h({ state }));
    },
    channel: {
      record: () => ({ name: "Laser PC", fingerprint: "A7KQ 3MZT 9XWD 4PLR" }),
      state: () => fake.current,
      open: async (): Promise<CloudGreeting | CloudState> => {
        if (opens !== null) {
          fake.current = opens;
          return opens;
        }
        fake.current = "ready";
        return {
          connectorName: "Laser PC",
          version: "0.1.0",
          protocol: 1,
          role: "Owner",
          clientName: "Marc's browser (A7KQ)",
          ownerLabel: "marc",
          controllerInfo: null,
          status: idle,
        } as CloudGreeting;
      },
      send(message: ConnectorMessage, priority = false) {
        fake.sent.push({ message, priority });
        queueMicrotask(() => reply(message, fake));
      },
      subscribe(handler: (event: { message: ConnectorMessage } | { state: CloudState }) => void) {
        handlers.add(handler);
        return () => void handlers.delete(handler);
      },
    } satisfies CloudChannel,
  };
  return fake;
}
type Fake = ReturnType<typeof fakeChannel>;

const words: Record<string, string> = {
  "use-the-lan": "Use the local network for this",
  "machine-offline": "Machine offline",
  "connection-lost": "Connection lost",
  "not-verified": "The connection to this machine could not be verified.",
};
const deps = {
  jobMessages: (jobId: string, name: string, text: string) => [
    JSON.stringify({ type: "SubmitJob", job_id: jobId, name, bytes: text.length }),
    JSON.stringify({ type: "JobChunk", job_id: jobId, index: 0, text }),
  ],
  fileCheck: () => ({ kind: "plain" as const }),
  newJobId: () => "6f9619ff-8b86-d011-b42d-00c04fc964ff",
  word: (key: string) => words[key] ?? key,
};

test("d3 69 the cloud transport tests, watches and reports the status in the host's shapes", async () => {
  const fake = fakeChannel(() => undefined);
  const transport = createCloudTransport("p1", fake.channel, deps);
  assert.equal(transport.kind, "cloud");
  assert.deepEqual(await transport.invoke("connector_pairing", { profileId: "p1" }), {
    kind: "paired",
    connectorName: "Laser PC",
    fingerprint: "A7KQ 3MZT 9XWD 4PLR",
  });
  const answer = await transport.invoke<{ kind: string; role: string; connectorName: string }>("connector_test", { profileId: "p1" });
  assert.equal(answer.kind, "connected");
  assert.equal(answer.role, "Owner");
  const seen: unknown[] = [];
  const off = cloudEvents.listen<unknown>("connector-event", (e) => seen.push(e.payload));
  await transport.invoke("connector_watch", { profileId: "p1" });
  fake.push(ready("j1") as unknown as ConnectorMessage);
  fake.setState("lost");
  off();
  assert.deepEqual(seen, [
    { profileId: "p1", kind: "status", status: ready("j1") },
    { profileId: "p1", kind: "lost" },
  ]);
});

test("d3 the cloud path carries Stop and Pause as priority records and nothing of the LAN-only commands", async () => {
  const fake = fakeChannel((message, f) => {
    if (message.type === "Stop") f.push({ ...idle, state: { name: "Done", result: "Stopped" } } as unknown as ConnectorMessage);
  });
  const transport = createCloudTransport("p1", fake.channel, deps);
  await transport.invoke("connector_test", { profileId: "p1" });
  fake.push({ type: "Status", state: { name: "Running" }, job: null, position: null, alarm: null });
  const stop = await transport.invoke<{ kind: string }>("connector_command", { profileId: "p1", command: "stop" });
  assert.equal(stop.kind, "done");
  assert.deepEqual(fake.sent.at(-1), { message: { type: "Stop" }, priority: true });
  const jog = await transport.invoke<{ kind: string; error: { message: string } }>("connector_command", { profileId: "p1", command: "jog" });
  assert.equal(jog.kind, "failed");
  assert.equal(jog.error.message, "Use the local network for this");
  await assert.rejects(transport.invoke("connector_read_settings", { profileId: "p1" }), /Use the local network for this/);
  assert.deepEqual(cloudCommand("pause", null), { message: { type: "Pause" }, priority: true });
  assert.equal(cloudCommand("start", idle), null, "no Start without a Ready job");
});

test("d3 84 a channel that does not open answers its state's words", async () => {
  const fake = fakeChannel(() => undefined, "offline");
  const transport = createCloudTransport("p1", fake.channel, deps);
  const answer = await transport.invoke<{ kind: string; error: { message: string } }>("connector_test", { profileId: "p1" });
  assert.deepEqual(answer, { kind: "failed", error: { kind: "other", message: "Machine offline" } });
});

test("d3 a page job goes as SubmitJob and its chunks and resolves at JobAccepted, then starts", async () => {
  const fake = fakeChannel((message, f) => {
    if (message.type === "JobChunk") f.push({ type: "JobAccepted", job_id: message.job_id as string });
    if (message.type === "Start") f.push({ ...ready("x"), state: { name: "Running" } } as unknown as ConnectorMessage);
  });
  const transport = createCloudTransport("p1", fake.channel, deps);
  await transport.invoke("connector_test", { profileId: "p1" });
  const answer = await transport.invoke<{ kind: string; jobId: string; resolution: { kind: string }; start: { kind: string } }>(
    "connector_send_page_job",
    { profileId: "p1", name: "lid.gcode", start: true, dialect: "gcode", mode: "laser" },
    new TextEncoder().encode("G0 X1\n"),
  );
  assert.equal(answer.kind, "resolved");
  assert.equal(answer.resolution.kind, "accepted");
  assert.equal(answer.start.kind, "started");
  assert.deepEqual(
    fake.sent.map((s) => s.message.type),
    ["SubmitJob", "JobChunk", "Start"],
  );
});

test("d3 the routing host sends a cloud profile's calls to its transport and every other to the host", async () => {
  const calls: string[] = [];
  const host: LinkHost = {
    invoke: async <T,>(command: string) => {
      calls.push(`host:${command}`);
      return { kind: "none" } as T;
    },
    listen: async () => () => undefined,
  };
  const fake = fakeChannel(() => undefined);
  const cloud = createCloudTransport("p2", fake.channel, deps);
  const routed = routingHost(host, (id) => (id === "p2" ? cloud : null));
  const store = createLinkStore(routed);
  const release = store.acquire("p2", "", true);
  const releaseLan = store.acquire("p1", "", true);
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(store.get("p2").link, "paired", "the cloud record reads as a pairing");
  assert.deepEqual(calls, ["host:connector_pairing"], "the LAN profile alone went to the host");
  release();
  releaseLan();
  assert.equal(hostTransport(host).kind, "host");
});

test("d3 92 the browser always goes through the cloud, the desktop on the LAN only with the same connector answering", () => {
  assert.equal(choosePath({ browser: true, enrolled: true, lanSameConnector: true, lanAnswered: true }), "cloud");
  assert.equal(choosePath({ browser: false, enrolled: true, lanSameConnector: true, lanAnswered: true }), "host");
  assert.equal(choosePath({ browser: false, enrolled: true, lanSameConnector: true, lanAnswered: false }), "cloud");
  assert.equal(choosePath({ browser: false, enrolled: true, lanSameConnector: false, lanAnswered: true }), "cloud");
  assert.equal(choosePath({ browser: false, enrolled: false, lanSameConnector: false, lanAnswered: false }), "host");
  const spki = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
  assert.equal(sameConnector("BA78 16BF 8F01 CFEA 4141 40DE 5DAE 2223", spki), true);
  assert.equal(sameConnector("BA78 16BF 8F01 CFEA 4141 40DE 5DAE 2224", spki), false);
  assert.equal(sameConnector(null, spki), false);
});

test("d3 83 an old connector takes no job or start through the cloud but Stop, Pause and status", async () => {
  const fake = fakeChannel((message, f) => {
    if (message.type === "Stop") f.push({ ...idle, state: { name: "Done", result: "Stopped" } } as unknown as ConnectorMessage);
  });
  const transport = createCloudTransport("p1", fake.channel, {
    ...deps,
    versionOk: (v: string) => v !== "0.1.0",
    updateText: (name: string, has: string) => `Update the connector: ${name} runs ${has}, this app needs 0.5.0 or newer.`,
  });
  const tested = await transport.invoke<{ kind: string }>("connector_test", { profileId: "p1" });
  assert.equal(tested.kind, "connected", "status still reads");
  fake.push(ready("j1") as unknown as ConnectorMessage);
  const start = await transport.invoke<{ kind: string; error: { message: string } }>("connector_command", { profileId: "p1", command: "start" });
  assert.deepEqual(start, { kind: "failed", error: { kind: "other", message: "Update the connector: Laser PC runs 0.1.0, this app needs 0.5.0 or newer." } });
  const send = await transport.invoke<{ kind: string }>("connector_send_page_job", { profileId: "p1", name: "a" }, new Uint8Array());
  assert.equal(send.kind, "failed");
  fake.push({ ...idle, state: { name: "Running" } } as unknown as ConnectorMessage);
  const stop = await transport.invoke<{ kind: string }>("connector_command", { profileId: "p1", command: "stop" });
  assert.equal(stop.kind, "done");
  assert.ok(!fake.sent.some((s) => s.message.type === "Start" || s.message.type === "SubmitJob"), "nothing of the job went");
});

test("d3 82 a watched channel that was lost opens again every 5 s until it is back", async () => {
  const fake = fakeChannel(() => undefined);
  let opens = 0;
  const open = fake.channel.open;
  fake.channel.open = async () => {
    opens += 1;
    return open();
  };
  const fire: (() => void)[] = [];
  const transport = createCloudTransport("p1", fake.channel, { ...deps, timers: { set: (run: () => void) => fire.push(run), clear: () => undefined } });
  await transport.invoke("connector_test", { profileId: "p1" });
  await transport.invoke("connector_watch", { profileId: "p1" });
  const before = opens;
  fake.setState("lost");
  assert.equal(fire.length, 1, "a retry is due");
  fire.shift()?.();
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(opens, before + 1, "the channel was opened again");
});

test("d3 75 a start the connector holds for its keyring is sent once more after the entries", async () => {
  let refused = false;
  const fake = fakeChannel((message, f) => {
    if (message.type !== "Start") return;
    if (!refused) {
      refused = true;
      f.push({ type: "Error", code: "KeyringBehind", message: "This machine waits for your latest change." });
      return;
    }
    f.push({ ...ready("j1"), state: { name: "Running" } } as unknown as ConnectorMessage);
  });
  const fire: (() => void)[] = [];
  const transport = createCloudTransport("p1", fake.channel, { ...deps, timers: { set: (run: () => void) => fire.push(run), clear: () => undefined } });
  await transport.invoke("connector_test", { profileId: "p1" });
  fake.push(ready("j1") as unknown as ConnectorMessage);
  const answer = transport.invoke<{ kind: string }>("connector_command", { profileId: "p1", command: "start" });
  await new Promise((r) => setTimeout(r, 0));
  // The retry waits a moment for the entries to reach the connector.
  fire.splice(0).forEach((run) => run());
  assert.equal((await answer).kind, "done");
  assert.equal(fake.sent.filter((s) => s.message.type === "Start").length, 2);
});

test("bkdk architect must 2: a watched cloud connector that announced canonical versions is asked for its machine config", async () => {
  const fake = fakeChannel(() => undefined);
  const plain = fake.channel.open;
  fake.channel.open = async () => {
    const greeting = (await plain()) as CloudGreeting;
    return { ...greeting, formats: { version: "0.1.0", canonical: [1] } } as CloudGreeting;
  };
  const transport = createCloudTransport("p1", fake.channel, deps);
  const seen: unknown[] = [];
  const off = cloudEvents.listen<unknown>("connector-event", (e) => seen.push(e.payload));
  await transport.invoke("connector_test", { profileId: "p1" });
  await transport.invoke("connector_watch", { profileId: "p1" });
  assert.deepEqual(fake.sent.at(-1)?.message, { type: "GetMachineConfig" });
  const held = { type: "MachineConfig", config: { format: 1 }, base: "b1" } as ConnectorMessage;
  fake.push(held);
  fake.push({ type: "Error", code: "UnknownType", message: "later" } as ConnectorMessage);
  off();
  assert.deepEqual(seen, [{ profileId: "p1", kind: "machineConfig", config: held }]);
});

test("bkdk a cloud connector that announced no canonical versions is never asked for a config", async () => {
  const fake = fakeChannel(() => undefined);
  const transport = createCloudTransport("p1", fake.channel, deps);
  await transport.invoke("connector_test", { profileId: "p1" });
  await transport.invoke("connector_watch", { profileId: "p1" });
  assert.equal(fake.sent.some((s) => s.message.type === "GetMachineConfig"), false);
});
