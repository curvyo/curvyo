// `specs/yccg-cloud` ux-notes 22.9 (criterion 80): Rotate credentials through the cloud sends
// `Rotate` inside the channel and reads the apps that must pair again; a refusal keeps the
// connector's words; it is greyed while no channel can carry it.
import assert from "node:assert/strict";
import { test } from "node:test";

import { rotateCauseKey, rotateOutcome, rotateThroughCloud, spkiFingerprint } from "../src/lib/connectorRotate.ts";
import type { CloudChannel, CloudGreeting, CloudState, ConnectorMessage } from "../src/lib/connectorTransport.ts";

function channelAnswering(answer: (message: ConnectorMessage) => ConnectorMessage | CloudState | null, state: CloudState = "ready") {
  const handlers = new Set<(event: { message: ConnectorMessage } | { state: CloudState }) => void>();
  const sent: ConnectorMessage[] = [];
  let current = state;
  const channel: CloudChannel = {
    record: () => ({ name: "Laser PC", fingerprint: "A7KQ 3MZT 9XWD 4PLR" }),
    state: () => current,
    open: async () => {
      current = "ready";
      return { connectorName: "Laser PC" } as CloudGreeting;
    },
    send(message) {
      sent.push(message);
      queueMicrotask(() => {
        const reply = answer(message);
        if (reply === null) return;
        if (typeof reply === "string") {
          current = reply;
          handlers.forEach((h) => h({ state: reply }));
        } else handlers.forEach((h) => h({ message: reply }));
      });
    },
    subscribe(handler) {
      handlers.add(handler);
      return () => void handlers.delete(handler);
    },
  };
  return { channel, sent };
}

const spki = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const words: Record<string, string> = { "connection-lost": "Connection lost", "machine-offline": "Machine offline" };
const word = (key: string) => words[key] ?? key;

test("d3 80 a rotation through the cloud sends Rotate and names who must pair again", async () => {
  const { channel, sent } = channelAnswering((m) =>
    m.type === "Rotate"
      ? { type: "Rotated", spki_sha256: spki, unpaired: [{ name: "Laptop", role: "Owner" }, { name: "Workshop PC", role: "Member" }] }
      : null,
  );
  const answer = await rotateThroughCloud(channel);
  assert.deepEqual(sent, [{ type: "Rotate" }]);
  assert.deepEqual(answer, { kind: "rotated", fingerprint: "BA78 16BF 8F01 CFEA 4141 40DE 5DAE 2223", unpaired: ["Laptop", "Workshop PC"] });
  assert.deepEqual(rotateOutcome(answer, word), { unpaired: ["Laptop", "Workshop PC"] });
});

test("d3 80 a refusal keeps the connector's words and a lost channel says so", async () => {
  const refused = await rotateThroughCloud(
    channelAnswering(() => ({ type: "Error", code: "OwnerRequired", message: "Only an owner may send this." })).channel,
  );
  assert.deepEqual(rotateOutcome(refused, word), { cause: "Only an owner may send this" });
  const lost = await rotateThroughCloud(channelAnswering(() => "lost").channel);
  assert.deepEqual(rotateOutcome(lost, word), { cause: "Connection lost" });
  let fire: (() => void) | null = null;
  const timers = { set: (run: () => void) => (fire = run), clear: () => undefined };
  const late = rotateThroughCloud(channelAnswering(() => null).channel, timers);
  await new Promise((r) => setTimeout(r, 0));
  (fire as unknown as () => void)();
  assert.deepEqual(rotateOutcome(await late, word), { cause: "Connection lost" });
});

test("d3 80 Rotate credentials is greyed only while no channel can carry it", () => {
  assert.equal(rotateCauseKey("ready"), null);
  assert.equal(rotateCauseKey("lost"), "connection-lost");
  assert.equal(rotateCauseKey("offline"), "offline-word");
  assert.equal(rotateCauseKey("notVerified"), "not-verified-word");
  assert.equal(spkiFingerprint(spki), "BA78 16BF 8F01 CFEA 4141 40DE 5DAE 2223");
});
