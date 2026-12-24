// The carried heads of a machine room (`specs/yccg-cloud` adrs.md §d.7 A1, note "carried heads"): the
// pin of a dial is the genesis and the union of every group device's heads from the devices list; a
// verified channel's heads go into this device's own slot, and a failed write never reaches the
// channel.
import { test } from "node:test";
import assert from "node:assert/strict";

import { createCloudChannel } from "../src/lib/cloudChannel.ts";
import { createMachinePins } from "../src/lib/machinePins.ts";

const ROOM = "c0".repeat(16);
const GENESIS = "9e".repeat(32);
const H1 = "11".repeat(32);
const H2 = "22".repeat(32);
const H3 = "33".repeat(32);

test("m1 a heads event writes the slot once and the next dial passes the union", () => {
  const writes: [string, string][] = [];
  const pins = createMachinePins(() => (room, headsJson) => void writes.push([room, headsJson]));
  // Another group device's heads reached this one through the devices list.
  pins.set([{ room: ROOM, genesis: GENESIS, heads: [H1] }]);
  assert.equal(pins.genesis(ROOM), GENESIS);
  assert.equal(pins.headsJson(ROOM), JSON.stringify([H1]), "the first dial starts from the carried heads");

  pins.onHeads(ROOM, [H3, H2]);
  assert.deepEqual(writes, [[ROOM, JSON.stringify([H2, H3])]], "this device's slot is written once, ascending");
  assert.equal(pins.headsJson(ROOM), JSON.stringify([H1, H2, H3]), "the next dial passes the union");

  // The list says it back (its union now holds all three): the pin is the list's.
  pins.set([{ room: ROOM, genesis: GENESIS, heads: [H1, H2, H3] }]);
  assert.equal(pins.headsJson(ROOM), JSON.stringify([H1, H2, H3]));
});

test("m1 a room that is not in the list has no pin and nothing is written for it", () => {
  const writes: string[] = [];
  const pins = createMachinePins(() => (room) => void writes.push(room));
  pins.set([]);
  pins.onHeads(ROOM, [H1]);
  assert.deepEqual(writes, []);
  assert.equal(pins.genesis(ROOM), "");
  assert.equal(pins.headsJson(ROOM), "[]");
});

test("m1 a failed heads write never ends or pauses a ready channel", async () => {
  const pins = createMachinePins(() => () => {
    throw new Error("the glue refused");
  });
  pins.set([{ room: ROOM, genesis: GENESIS, heads: [] }]);
  const room = {
    next_send: () => undefined,
    receive: () =>
      JSON.stringify([
        { kind: "record", name: "Shop laser", fingerprint: "K3QF", lanSpki: null },
        { kind: "ready" },
        { kind: "heads", heads: [H1] },
        { kind: "message", text: JSON.stringify({ type: "Status", state: { name: "Running" }, job: { line: 3, lines: 10 } }) },
      ]),
    open_channel: () => "[]",
    send_message: () => "[]",
    send_keyring_entries: () => "[]",
    close_channel: () => "[]",
    tick: () => "[]",
    admitted: () => true,
    has_channel: () => true,
    connector_in_room: () => true,
  };
  const socket = { binaryType: "", readyState: 1, send: () => undefined, close: () => undefined, onopen: null, onmessage: null, onclose: null, onerror: null };
  const channel = createCloudChannel({
    room: () => room,
    socket: () => socket as never,
    now: () => 0,
    random: (n) => new Uint8Array(n),
    timers: { set: () => 0, clear: () => undefined, every: () => 0 },
    heads: (heads) => pins.onHeads(ROOM, heads),
  });
  const opened = channel.open();
  (socket as { onmessage: ((e: { data: Uint8Array }) => void) | null }).onmessage?.({ data: new Uint8Array([1]) });
  const answer = await opened;
  assert.equal(typeof answer, "object", "the greeting still came: the job's status was read after the failed write");
  assert.equal(channel.state(), "ready");
});
