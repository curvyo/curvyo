// `specs/yccg-cloud` c2 (criterion 47 c and d, ux-notes 20.2): one opening at a time, the delay
// before line 2 changes, numbers never past the total, the complete arrival, the four ways an
// opening does not end, nothing opened over new work and the focus after a late arrival.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  CloudOpening,
  NO_ANSWER_MS,
  OFFLINE_GRACE_MS,
  RECEIVING_DELAY_MS,
  focusAfterArrival,
  opensOnArrival,
  parseProgress,
} from "../src/lib/cloudOpen.ts";

const LID = { document: "11".repeat(16), path: ["Lid.curvyo"], name: "Lid" };
const LEFT = { document: "22".repeat(16), path: ["Left.curvyo"], name: "Left" };
const facts = { progress: null, fileHere: false, online: true, refused: false, storageFull: false };

test("a new press cancels the running opening, the same press changes nothing", () => {
  const opening = new CloudOpening();
  assert.equal(opening.press(LID, 0), null);
  assert.equal(opening.press(LID, 10), null);
  assert.deepEqual(opening.press(LEFT, 20), LID);
  assert.deepEqual(opening.target, LEFT);
  assert.deepEqual(opening.cancel(), LEFT);
  assert.equal(opening.target, null);
});

test("line 2 changes after the delay, announces once and never passes the total", () => {
  const opening = new CloudOpening();
  opening.press(LID, 0);
  opening.look(10, { ...facts, progress: { done: false, shown: 5_000_000, total: 3_400_000 } });
  assert.equal(opening.row(RECEIVING_DELAY_MS - 1)?.shown, false);
  const row = opening.row(RECEIVING_DELAY_MS);
  assert.equal(row?.shown, true);
  assert.equal(row?.announce, true);
  assert.deepEqual(row?.numbers, [3_400_000, 3_400_000]);
  assert.equal(opening.row(RECEIVING_DELAY_MS + 1)?.announce, false);
  opening.look(20, { ...facts, progress: { done: false, shown: null, total: null } });
  assert.equal(opening.row(400)?.numbers, null, "an unconverted room shows no numbers");
});

test("the opening completes once its file is here and the fetch is done", () => {
  const opening = new CloudOpening();
  opening.press(LID, 0);
  assert.equal(opening.look(5, { ...facts, progress: { done: true, shown: 9, total: 9 } }).kind, "wait");
  const done = opening.look(6, { ...facts, progress: { done: true, shown: 9, total: 9 }, fileHere: true });
  assert.deepEqual(done, { kind: "complete", target: LID });
  assert.equal(opening.target, null);
});

test("each way an opening does not end has its cause", () => {
  const cases: [Partial<typeof facts>, number, string][] = [
    [{ storageFull: true }, 1, "storage-full"],
    [{ refused: true }, 1, "refused"],
    [{ online: false }, OFFLINE_GRACE_MS, "connection-lost"],
    [{}, NO_ANSWER_MS, "no-answer"],
  ];
  for (const [change, at, why] of cases) {
    const opening = new CloudOpening();
    opening.press(LID, 0);
    if (change.online === false) {
      assert.equal(opening.look(0, { ...facts, ...change }).kind, "wait", "a reconnect is not a loss");
    }
    assert.deepEqual(opening.look(at, { ...facts, ...change }), { kind: "failed", target: LID, why });
  }
  const moving = new CloudOpening();
  moving.press(LID, 0);
  moving.look(NO_ANSWER_MS - 1, { ...facts, progress: { done: false, shown: 1, total: 9 } });
  assert.equal(moving.look(NO_ANSWER_MS + 1, { ...facts, progress: { done: false, shown: 1, total: 9 } }).kind, "wait");
});

test("nothing opens over new work; the focus after a late arrival", () => {
  assert.equal(opensOnArrival({ emptyProjectAtPress: true, drewMeanwhile: true }), false);
  assert.equal(opensOnArrival({ emptyProjectAtPress: true, drewMeanwhile: false }), true);
  assert.equal(opensOnArrival({ emptyProjectAtPress: false, drewMeanwhile: true }), true);
  assert.equal(focusAfterArrival("row"), "row");
  assert.equal(focusAfterArrival("canvas"), "canvas");
  assert.equal(focusAfterArrival("body"), "canvas");
  assert.equal(focusAfterArrival("elsewhere"), "stay");
});

test("the progress JSON", () => {
  assert.equal(parseProgress(""), null);
  assert.deepEqual(parseProgress('{"done":false,"shown":null,"total":null}'), { done: false, shown: null, total: null });
  assert.deepEqual(parseProgress('{"done":true,"shown":3,"total":4}'), { done: true, shown: 3, total: 4 });
});
