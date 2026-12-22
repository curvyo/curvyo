// The loser of the founding race deletes its own just-founded group room and nothing else
// (`specs/yccg-cloud` criterion 133 e).
import assert from "node:assert/strict";
import { test } from "node:test";

import { DROP_MS, type DropFacts, dropFounded, mayDrop } from "../src/lib/dropFounded.ts";

const LOST: DropFacts = { word: "linked-account", foundedHere: true, alone: true };

/** A run with a clock that only `sleep` moves. */
function run(over: { facts?: Partial<DropFacts>; ask?: string; deletedAt?: number } = {}) {
  const log: string[] = [];
  let now = 1000;
  const result = dropFounded({
    facts: () => ({ ...LOST, ...over.facts }),
    askDelete: () => {
      log.push("delete");
      return over.ask ?? "";
    },
    deleted: () => over.deletedAt !== undefined && now >= 1000 + over.deletedAt,
    letGo: () => log.push(`let go at ${now - 1000}`),
    forget: async () => {
      log.push("forget");
    },
    now: () => now,
    sleep: async (ms) => {
      now += ms;
    },
  });
  return { log, result };
}

test("the room is deleted first, then the group is let go, then its record and keys are forgotten", async () => {
  const { log, result } = run({ deletedAt: 200 });
  assert.deepEqual(await result, { kind: "dropped", deleted: true });
  assert.deepEqual(log, ["delete", "let go at 200", "forget"]);
});

test("a deletion that does not come within 5 s still forgets the group", async () => {
  const { log, result } = run();
  assert.deepEqual(await result, { kind: "dropped", deleted: false });
  assert.deepEqual(log, ["delete", `let go at ${DROP_MS}`, "forget"]);
});

test("offline nothing is waited for", async () => {
  const { log, result } = run({ ask: "Not connected." });
  assert.deepEqual(await result, { kind: "dropped", deleted: false });
  assert.deepEqual(log, ["delete", "let go at 0", "forget"]);
});

test("nothing is touched for a group from storage, one with a second device, or any other answer", async () => {
  for (const facts of [{ foundedHere: false }, { alone: false }, { word: "done" }, { word: "linked-room" }, { word: "store" }, { word: "" }]) {
    const { log, result } = run({ facts, deletedAt: 0 });
    assert.deepEqual(await result, { kind: "refused" }, JSON.stringify(facts));
    assert.deepEqual(log, [], JSON.stringify(facts));
    assert.equal(mayDrop({ ...LOST, ...facts }), false);
  }
});
