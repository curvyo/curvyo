// `specs/yccg-cloud` UX review M4 to M9 (ux-notes 22.2 S1, S3; 22.6): the footer's job path through
// the cloud. Send job... sends the picked file; a later open of a ready channel answers with the
// latest status (no stale "Running" after a Stop, no empty block after a Pause); a Stop that finds
// no channel within 10 s says so under the job block, which stays; the start warning stands in the
// safety checklist when the checklist comes first.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { type MachineRoomLike, type SocketLike, createCloudChannel } from "../src/lib/cloudChannel.ts";
import {
  type CloudChannel,
  type CloudGreeting,
  type CloudState,
  type ConnectorMessage,
  CLOUD_COMMANDS,
  STOP_REACH_MS,
  createCloudTransport,
  fileLines,
} from "../src/lib/connectorTransport.ts";
import { type LinkEntry, createLinkStore } from "../src/lib/connectorLink.ts";
import { controlsLine, ownFailureBelow, stopNotSent } from "../src/lib/machineControls.ts";
import type { StatusMessage } from "../src/lib/connectorText.ts";

const source = (rel: string) => readFileSync(new URL(`../src/${rel}`, import.meta.url), "utf8");

const running = (line: number): StatusMessage =>
  ({ type: "Status", state: { name: "Running" }, job: { job_id: "j1", line, lines: 168, elapsed_ms: 1000 }, position: null, alarm: null }) as StatusMessage;
const idle = { type: "Status", state: { name: "Idle" }, job: null, position: null, alarm: null } as StatusMessage;

function channelOf(reply: (message: ConnectorMessage, push: (m: ConnectorMessage) => void) => void, opens: CloudState | null = null) {
  const handlers = new Set<(event: { message: ConnectorMessage } | { state: CloudState }) => void>();
  const sent: ConnectorMessage[] = [];
  const waits: (number | undefined)[] = [];
  const push = (message: ConnectorMessage) => handlers.forEach((h) => h({ message }));
  let state: CloudState = "connecting";
  const channel: CloudChannel = {
    record: () => ({ name: "Laser PC", fingerprint: "A7KQ" }),
    state: () => state,
    open: async (ms?: number) => {
      waits.push(ms);
      if (opens !== null) {
        state = opens;
        return opens;
      }
      state = "ready";
      return { connectorName: "Laser PC", version: "0.1.0", protocol: 1, role: "Owner", clientName: "B", ownerLabel: null, controllerInfo: null, status: idle } as CloudGreeting;
    },
    send(message) {
      sent.push(message);
      queueMicrotask(() => reply(message, push));
    },
    subscribe(handler) {
      handlers.add(handler);
      return () => void handlers.delete(handler);
    },
  };
  return { channel, sent, waits };
}

const words: Record<string, string> = { "use-the-lan": "Use the local network for this", "connection-lost": "Connection lost", "machine-offline": "Machine offline" };
const deps = {
  jobMessages: (jobId: string, name: string, text: string, dialect: string, mode: string) => [
    JSON.stringify({ type: "SubmitJob", job_id: jobId, name, bytes: text.length, dialect, mode }),
    JSON.stringify({ type: "JobChunk", job_id: jobId, index: 0, text }),
  ],
  fileCheck: () => ({ kind: "plain" as const }),
  newJobId: () => "6f9619ff-8b86-d011-b42d-00c04fc964ff",
  word: (key: string) => words[key] ?? key,
};

test("m4 Send job... through the cloud sends the picked file and answers in the host's shape", async () => {
  assert.ok(CLOUD_COMMANDS.has("connector_send_job"));
  const c = channelOf((message, push) => {
    if (message.type === "SubmitJob") push({ type: "JobAccepted", job_id: message.job_id });
  });
  const transport = createCloudTransport("p1", c.channel, { ...deps, pickFile: async () => ({ name: "cut.nc", text: "G0 X1\nG1 X2\n\n" }) });
  const answer = await transport.invoke<{ kind: string; name: string; lines: number; bytes: number }>("connector_send_job", { profileId: "p1" });
  assert.deepEqual(answer, { kind: "ready", name: "cut.nc", lines: 2, bytes: 13 });
  assert.equal(c.sent[0].type, "SubmitJob");
  assert.equal(c.sent[0].dialect, "gcode", "a connector that named no controller takes a laser's G-code");
  assert.equal(fileLines("a\r\nb\n"), 2);

  const refused = createCloudTransport("p2", channelOf((message, push) => {
    if (message.type === "SubmitJob") push({ type: "JobRejected", job_id: message.job_id, reason: "NotAscii" });
  }).channel, { ...deps, pickFile: async () => ({ name: "x.nc", text: "é" }) });
  assert.deepEqual(await refused.invoke("connector_send_job", { profileId: "p2" }), { kind: "rejected", name: "x.nc", reason: "NotAscii" });
  const cancelled = createCloudTransport("p3", channelOf(() => undefined).channel, { ...deps, pickFile: async () => null });
  assert.deepEqual(await cancelled.invoke("connector_send_job", { profileId: "p3" }), { kind: "cancelled" });
  // Without a file pick (never in the app) it is the LAN's words, not "Connector error".
  const lanOnly = createCloudTransport("p4", channelOf(() => undefined).channel, deps);
  assert.deepEqual(await lanOnly.invoke("connector_send_job", { profileId: "p4" }), { kind: "failed", error: { kind: "other", message: "Use the local network for this" } });
  assert.match(source("hooks/useMachineControls.ts"), /function thrown\(error: unknown\): LinkError/);
});

function standInRoom() {
  let events = "[]";
  const room: MachineRoomLike = {
    next_send: () => undefined,
    receive: () => {
      const now = events;
      events = "[]";
      return now;
    },
    open_channel: () => "[]",
    send_message: () => "[]",
    send_keyring_entries: () => "[]",
    close_channel: () => "[]",
    tick: () => "[]",
    admitted: () => true,
    has_channel: () => false,
    connector_in_room: () => true,
  };
  const socket: SocketLike = { binaryType: "", readyState: 1, send: () => undefined, close: () => undefined, onopen: null, onmessage: null, onclose: null, onerror: null };
  const deliver = (list: object[]) => {
    events = JSON.stringify(list);
    socket.onmessage?.({ data: new Uint8Array([1]) });
  };
  return { room, socket, deliver };
}

const msg = (m: object) => ({ kind: "message", text: JSON.stringify(m) });

test("m6 m9 a later open of a ready channel answers with the latest status, not the first", async () => {
  const s = standInRoom();
  const channel = createCloudChannel({ room: () => s.room, socket: () => s.socket, now: () => 0, random: (n) => new Uint8Array(n), timers: { set: () => 0, clear: () => undefined, every: () => 0 } });
  const first = channel.open();
  s.deliver([{ kind: "record", name: "Laser PC", fingerprint: "A7KQ", lanSpki: null }, { kind: "ready" }, msg(running(10))]);
  assert.equal(typeof (await first), "object");
  s.deliver([msg({ ...running(9), state: { name: "Paused" } })]);
  const paused = await channel.open();
  assert.equal(typeof paused === "object" && paused.status.state.name, "Paused", "a Pause's refresh keeps the job block");
  s.deliver([msg({ ...idle, state: { name: "Done", result: "Stopped" } })]);
  const stopped = await channel.open();
  assert.equal(typeof stopped === "object" && stopped.status.state.name, "Done", "no stale Running after a Stop");
});

test("m7 a Stop through the cloud waits 10 s for a channel and says it did not reach the connector under the job block", async () => {
  const c = channelOf(() => undefined, "lost");
  const transport = createCloudTransport("p1", c.channel, deps);
  const answer = await transport.invoke<{ kind: string }>("connector_command", { profileId: "p1", command: "stop" });
  assert.equal(answer.kind, "failed");
  assert.deepEqual(c.waits, [STOP_REACH_MS]);
  assert.equal(STOP_REACH_MS, 10_000);

  const store = createLinkStore({ invoke: async () => undefined as never, listen: async () => () => undefined });
  store.patch("p1", { link: "paired", status: running(58), lost: true, paired: { connectorName: "Laser PC", fingerprint: "A7KQ" } });
  const entry: LinkEntry = store.get("p1");
  assert.equal(stopNotSent("stop", "cloud:room", entry, answer), "Stop");
  assert.equal(stopNotSent("pause", "cloud:room", entry, answer), "Pause");
  assert.equal(stopNotSent("stop", "10.0.0.5", entry, answer), null, "the LAN keeps its own words");
  assert.equal(stopNotSent("stop", "cloud:room", { ...entry, status: idle }, answer), null, "no job, nothing to say");
  const own = { sending: false, failure: { text: "Stop did not reach Laser PC: it cannot be reached.", failure: true, below: true } };
  assert.equal(ownFailureBelow(entry, own), own.failure.text);
  const line = controlsLine(entry, own);
  assert.equal(line?.text, "Connection lost", "the job block stays with the last values");
  assert.deepEqual(line?.bar, { line: 58, lines: 168, failure: false });
});

test("1tx9 C the first Start through the cloud sends Start at once, with no arming press before it", async () => {
  const ready = { type: "Status", state: { name: "Ready" }, job: { job_id: "j1", line: 0, lines: 168, elapsed_ms: 0 }, position: null, alarm: null } as StatusMessage;
  const c = channelOf((message, push) => {
    if (message.type === "Start") push(running(1));
  });
  const channel: CloudChannel = {
    ...c.channel,
    open: async () => ({ connectorName: "Laser PC", version: "0.1.0", protocol: 1, role: "Owner", clientName: "B", ownerLabel: null, controllerInfo: null, status: ready }) as CloudGreeting,
  };
  const transport = createCloudTransport("p1", channel, deps);
  await transport.invoke("connector_command", { profileId: "p1", command: "start" });
  assert.deepEqual(c.sent.map((m) => m.type), ["Start"], "the first press is the only press");
  // The footer's Start and Send to machine carry no arming for a cloud path any more.
  const toolbar = source("components/panel/MachineToolbar.tsx");
  assert.doesNotMatch(toolbar, /startWarning|useDeleteArm|START_ARM/);
  assert.match(toolbar, /setAskedFor\(startLabel\);\n\s+startCommand\(\);/);
  assert.doesNotMatch(source("components/panel/OutputActions.tsx"), /startWarning|cloudStartWarning/);
  assert.doesNotMatch(source("components/panel/SendToMachine.tsx"), /warning/);
});

test("S1b-C31 Send job... through the cloud sends an E1 file as rs274ngc and never a refused one as G-code", async () => {
  const e1 = "(curvyo canonical 1 spindle)\nG21\nM2\n";
  const sentDialects: string[] = [];
  const open = (profile: string, check: { kind: "plain" } | { kind: "canonical" } | { kind: "refused"; text: string }) => {
    const c = channelOf((message, push) => {
      if (message.type === "SubmitJob") {
        sentDialects.push(String(message.dialect));
        push({ type: "JobAccepted", job_id: message.job_id });
      }
    });
    const transport = createCloudTransport(profile, c.channel, { ...deps, fileCheck: () => check, pickFile: async () => ({ name: "hello.ngc", text: e1 }) });
    return { c, transport };
  };
  const canonical = open("c1", { kind: "canonical" });
  const answer = await canonical.transport.invoke<{ kind: string }>("connector_send_job", { profileId: "c1" });
  assert.equal(answer.kind, "ready");
  assert.deepEqual(sentDialects, ["rs274ngc"], "the E1 file goes as the canonical format");
  const refused = open("c2", { kind: "refused", text: "Line 1: canonical 2 needs a newer connector" });
  const no = await refused.transport.invoke("connector_send_job", { profileId: "c2" });
  assert.deepEqual(no, { kind: "rejected", name: "hello.ngc", reason: "NotCanonical", text: "Line 1: canonical 2 needs a newer connector" });
  assert.deepEqual(sentDialects, ["rs274ngc"], "a refused file sends nothing, never as G-code");
  assert.equal(refused.c.sent.length, 0);
  const plain = open("c3", { kind: "plain" });
  await plain.transport.invoke("connector_send_job", { profileId: "c3" });
  assert.equal(sentDialects[1], "gcode", "any other file goes as before");
});
