// The fifth UX pass of b4b (`specs/yccg-cloud/plan.md` "b4b UX fixes, fifth pass"): the page's
// decisions as pure rules. The hooks and components that call them are covered by `tsc` only.
import assert from "node:assert/strict";
import { test } from "node:test";

import { ownRowTarget } from "../src/lib/changeFocus.ts";
import { leaveRoute, settleStep } from "../src/lib/leaveRoute.ts";
import { groupDrawn, restoreTimeoutKey } from "../src/lib/restoreSteps.ts";

test("M2: Leave on a deleted or removed group takes no server step, with or without a recovery code", () => {
  assert.equal(leaveRoute({ deleted: true, removed: false, recoveryRows: 1 }), "local");
  assert.equal(leaveRoute({ deleted: true, removed: false, recoveryRows: 0 }), "local");
  assert.equal(leaveRoute({ deleted: false, removed: true, recoveryRows: 2 }), "local");
  assert.equal(leaveRoute({ deleted: false, removed: false, recoveryRows: 1 }), "recovery-first");
  assert.equal(leaveRoute({ deleted: false, removed: false, recoveryRows: 0 }), "plain");
});

test("M2: the wait for the recovery code's removal ends when the room is gone", () => {
  const live = { settled: false, gone: false, elapsedMs: 0, limitMs: 8000 };
  assert.equal(settleStep(live), "wait");
  assert.equal(settleStep({ ...live, settled: true }), "done");
  assert.equal(settleStep({ ...live, elapsedMs: 8000 }), "fail");
  assert.equal(settleStep({ ...live, gone: true }), "gone", "answers deleted at that moment: leave locally");
  assert.equal(settleStep({ ...live, gone: true, elapsedMs: 9000 }), "gone", "not a failed leave");
});

test("M1: a group a restore attached is not drawn until it joined", () => {
  assert.equal(groupDrawn({ removed: false }, true), false);
  assert.equal(groupDrawn({ removed: false }, false), true);
  assert.equal(groupDrawn({ removed: true }, false), false);
  assert.equal(groupDrawn(null, false), false);
});

test("minor 1: a restore that ran out of time while adding says the not-joined line", () => {
  assert.equal(restoreTimeoutKey("reading"), "timeout");
  assert.equal(restoreTimeoutKey("group"), "join-failed");
});

test("minor 2: the own row's focus goes to its details or its name, never Leave", () => {
  assert.equal(ownRowTarget({ details: true, name: true }), "details");
  assert.equal(ownRowTarget({ details: false, name: true }), "name");
  assert.equal(ownRowTarget({ details: false, name: false }), "");
});
