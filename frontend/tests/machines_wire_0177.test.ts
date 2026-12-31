// `specs/0177` criteria 17 and 23: the app reads core's golden messages of several machines, names
// the machine on what it sends through the cloud and speaks the connector's protocol.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { createCloudChannel, type MachineRoomLike, type SocketLike } from "../src/lib/cloudChannel.ts";
import { APP_PROTOCOL } from "../src/lib/connectorText.ts";

const core = (path: string) => readFileSync(new URL(`../../curvyo-connector-core/${path}`, import.meta.url), "utf8");
const golden = (name: string) => JSON.parse(core(`tests/fixtures/messages/${name}.json`));

const NO_TIMERS = { set: () => 0, clear: () => undefined, every: () => 0 };

/** A channel whose room delivers `messages` and keeps what is sent. */
function channelOf(messages: object[]) {
  const sent: Record<string, unknown>[] = [];
  let next: object[] = messages;
  const room: MachineRoomLike = {
    next_send: () => undefined,
    receive: () => {
      const events = next.map((m) => ({ kind: "message", text: JSON.stringify(m) }));
      next = [];
      return JSON.stringify(events);
    },
    open_channel: () => "[]",
    send_message: (text) => {
      sent.push(JSON.parse(text));
      return "[]";
    },
    send_keyring_entries: () => "[]",
    close_channel: () => "[]",
    tick: () => "[]",
    admitted: () => true,
    has_channel: () => true,
    connector_in_room: () => true,
  };
  const socket: SocketLike = { binaryType: "", readyState: 1, send: () => undefined, close: () => undefined, onopen: null, onmessage: null, onclose: null, onerror: null };
  const channel = createCloudChannel({ room: () => room, socket: () => socket, now: () => 0, random: (n) => new Uint8Array(n), timers: NO_TIMERS });
  const opened = channel.open();
  const deliver = (more: object[]) => {
    next = [...next, ...more];
    socket.onmessage?.({ data: new Uint8Array([1]) });
  };
  deliver([]);
  return { channel, opened, deliver, sent };
}

const hello = { type: "Hello", version: "0.1.0", protocol: 2 };

test("the only machine of the list is asked for its status and named on a Stop", async () => {
  const [laser] = golden("machines_two").machines;
  const status = JSON.parse(core("tests/fixtures/envelopes/status_machine.json"));
  assert.equal(status.machine, laser.id);
  const c = channelOf([hello, { type: "Welcome", connector_name: "PC" }, { type: "Machines", machines: [laser] }]);
  assert.deepEqual(c.sent, [{ type: "GetStatus", machine: laser.id }]);
  c.deliver([{ ...status, machine: "33333333-3333-4333-8333-333333333333", state: { name: "Alarm" } }, status]);
  const greeting = await c.opened;
  assert.ok(typeof greeting === "object");
  assert.equal(greeting.status?.state.name, "Running", "another machine's status is not taken");
  assert.equal(greeting.controllerInfo?.firmware, "1.1h");
  assert.deepEqual(greeting.logHeads, { admin: null, machines: { [laser.id]: laser.jobs_head } });
  c.channel.send({ type: "Stop" }, true);
  assert.deepEqual(c.sent.at(-1), { type: "Stop", machine: laser.id });
});

test("each machine of a list of two is asked for its status; one that cannot say it holds nobody back", async () => {
  const two = golden("machines_two");
  const [laser, router] = two.machines;
  const c = channelOf([hello, two]);
  assert.deepEqual(c.sent, [
    { type: "GetStatus", machine: laser.id },
    { type: "GetStatus", machine: router.id },
  ]);
  c.deliver([
    { type: "Status", machine: laser.id, state: { name: "Idle" } },
    { type: "Error", machine: router.id, code: "WrongState" },
  ]);
  const greeting = await c.opened;
  assert.ok(typeof greeting === "object");
  assert.equal(greeting.status, null, "no machine stands for the connector");
  assert.deepEqual(Object.keys(greeting.statuses ?? {}), [laser.id]);
  c.channel.send({ type: "GetLogSince", log: "Admin", n: 1 });
  assert.deepEqual(c.sent.at(-1), { type: "GetLogSince", log: "Admin", n: 1 });
});

test("an older connector is told apart at its Hello", async () => {
  const c = channelOf([{ ...hello, protocol: 1 }]);
  assert.equal(await c.opened, "connectorTooOld");
});

test("the app speaks the connector's protocol", () => {
  assert.ok(core("src/handshake.rs").includes(`PROTOCOL_VERSION: u32 = ${APP_PROTOCOL};`));
});
