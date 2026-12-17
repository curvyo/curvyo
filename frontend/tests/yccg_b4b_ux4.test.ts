// The fourth UX pass of b4b (`specs/yccg-cloud/plan.md` "b4b UX fixes, fourth pass"): the page's
// decisions as pure rules. The hooks and components that call them are covered by `tsc` only.
import assert from "node:assert/strict";
import { test } from "node:test";

import { addFocusTarget } from "../src/lib/changeFocus.ts";
import { linkButtonShown } from "../src/lib/linkAccount.ts";
import { groupActs } from "../src/lib/recoveryCode.ts";
import { JOIN_MS, restoreJoinStep } from "../src/lib/restoreSteps.ts";

const live = { room: "6e".repeat(16), made: true, online: false, refused: false, elapsedMs: 0 };

test("M1: a restore says joined only once its group is online here and then stored", () => {
  assert.equal(restoreJoinStep({ ...live, room: "" }), "fail", "no room read: nothing to join");
  assert.equal(restoreJoinStep({ ...live, made: false }), "fail", "no group made");
  assert.equal(restoreJoinStep(live), "wait");
  assert.equal(restoreJoinStep({ ...live, online: true }), "store");
  assert.equal(restoreJoinStep({ ...live, refused: true, online: true }), "fail", "refused or removed");
  assert.equal(restoreJoinStep({ ...live, elapsedMs: JOIN_MS - 1 }), "wait");
  assert.equal(restoreJoinStep({ ...live, elapsedMs: JOIN_MS }), "fail", "not online in time");
  assert.equal(JOIN_MS, 30_000);
});

test("minor 1: after a lost founding the Link row draws no button; other alerts keep it", () => {
  assert.equal(linkButtonShown("founding-lost"), false);
  assert.equal(linkButtonShown("linked-account"), true);
  assert.equal(linkButtonShown("timeout"), true);
  assert.equal(linkButtonShown(null), true);
});

test("minor 3: a deleted group offers no group act, Add device included; no group still offers Add device", () => {
  assert.deepEqual(groupActs({ deleted: true }), { own: false, remove: false, add: false });
  assert.deepEqual(groupActs({}), { own: true, remove: true, add: true });
  assert.deepEqual(groupActs({ removed: true }), { own: false, remove: false, add: true });
  assert.deepEqual(groupActs(null), { own: false, remove: false, add: true });
});

test("minor 4: a focus meant for Add device lands on something enabled", () => {
  assert.equal(addFocusTarget(true, true), "add");
  assert.equal(addFocusTarget(false, true), "first-enabled", "greyed Add device");
  assert.equal(addFocusTarget(false, false), "heading", "nothing enabled in My devices");
});
