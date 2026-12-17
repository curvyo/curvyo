// The sixth UX pass of b4b (`specs/yccg-cloud/plan.md` "b4b UX fixes, sixth pass"): the page's
// decisions as pure rules. The hooks and components that call them are covered by `tsc` only.
import assert from "node:assert/strict";
import { test } from "node:test";

import { restoreEntry } from "../src/lib/recoveryCode.ts";
import { accountGroupRoom, deviceRowsShown, groupDrawn, uniqueKeys } from "../src/lib/restoreSteps.ts";

const own = { member: "", label: "Chrome", own: true };
const view = {
  room: "r1",
  rows: [
    { member: "a", label: "Laptop", own: false },
    { member: "b", label: "Chrome", own: true },
    { member: "c", label: "Phone", own: false },
  ],
};

test("N1: while a restore holds the group no member row is drawn, one placeholder only", () => {
  const rows = deviceRowsShown(view, groupDrawn(view, true), own);
  assert.deepEqual(rows, [own]);
  assert.equal(new Set(rows.map((r) => r.member || "own")).size, rows.length);
});

test("N1: a drawn group lists its members with unique keys; no group or no rows draws the placeholder", () => {
  const rows = deviceRowsShown(view, groupDrawn(view, false), own);
  assert.equal(rows.length, 3);
  assert.equal(new Set(rows.map((r) => r.member || "own")).size, 3);
  assert.deepEqual(deviceRowsShown(null, false, own), [own]);
  assert.deepEqual(deviceRowsShown({ rows: [] }, true, own), [own]);
});

test("N1: repeated texts get unique keys", () => {
  assert.deepEqual(uniqueKeys(["a", "b", "a", "a"]), ["a", "b", "a#1", "a#2"]);
  assert.deepEqual(uniqueKeys([]), []);
});

test("N2: the passkey restore holds its form and the account reads nothing of the group until joined", () => {
  const facts = { desktop: false, signedIn: true, accountLinked: true };
  assert.equal(restoreEntry({ ...facts, inGroup: groupDrawn(view, true) }), "account", "form stays while joining");
  assert.equal(restoreEntry({ ...facts, inGroup: groupDrawn(view, false) }), "none");
  assert.equal(accountGroupRoom(view, true), "", "no Linked word, no Link row while joining");
  assert.equal(accountGroupRoom(view, false), "r1");
  assert.equal(accountGroupRoom({ ...view, deleted: true }, false), "");
  assert.equal(accountGroupRoom({ ...view, removed: true }, false), "");
});
