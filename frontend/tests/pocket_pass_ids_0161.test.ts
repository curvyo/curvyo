// `specs/0161-cnc-output` UX 30.2: a pass's row keeps its key, fold and focus when passes move.
import assert from "node:assert/strict";
import { test } from "node:test";

import { passIdsAfter, passIdsFor } from "../src/lib/pocketPasses.ts";

test("a moved pass keeps its id and the others shift", () => {
  assert.deepEqual(passIdsAfter([10, 11, 12], { kind: "move", from: 2, to: 1 }), [10, 12, 11]);
  // A second Alt+Up moves the same pass again, now from position 1.
  assert.deepEqual(passIdsAfter([10, 12, 11], { kind: "move", from: 1, to: 0 }), [12, 10, 11]);
  assert.deepEqual(passIdsAfter([10, 11, 12], { kind: "delete", at: 1 }), [10, 12]);
});

test("ids follow the pass count: an added pass gets a fresh id, a removed tail drops", () => {
  let n = 20;
  assert.deepEqual(passIdsFor([10, 11], 3, () => n++), [10, 11, 20]);
  assert.deepEqual(passIdsFor([10, 11, 12], 2, () => n++), [10, 11]);
  assert.deepEqual(passIdsFor([10, 11], 2, () => n++), [10, 11]);
});
