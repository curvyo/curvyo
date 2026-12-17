// The seventh UX pass of b4b (`specs/yccg-cloud/plan.md` "b4b UX fixes, seventh pass"): what a
// passkey restore does with a stored group record, as a pure rule.
import assert from "node:assert/strict";
import { test } from "node:test";

import { restoreRetry } from "../src/lib/restoreSteps.ts";

test("N3: nothing stored: the restore goes on", () => {
  assert.equal(restoreRetry({ stored: false, shown: false }), "restore");
});

test("N3: a record stored but no group shown (a join that did not finish): the restore goes on and joins", () => {
  assert.equal(restoreRetry({ stored: true, shown: false }), "restore");
});

test("N3: a group shown is the true paired-already case", () => {
  assert.equal(restoreRetry({ stored: true, shown: true }), "paired");
  assert.equal(restoreRetry({ stored: false, shown: true }), "paired");
});
