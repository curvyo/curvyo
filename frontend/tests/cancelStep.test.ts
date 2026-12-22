// `specs/yccg-cloud` c1 UX pass 2, N4: Cancel shows progress at once and is not pressed twice.
import assert from "node:assert/strict";
import { test } from "node:test";

import { cancelStep } from "../src/lib/cancelStep.ts";

test("Cancel of an attempt shows the progress words at once", () => {
  assert.equal(cancelStep("not-made", true), "wait");
  assert.equal(cancelStep("making", true), "wait");
});

test("a second press while the first waits is ignored", () => {
  assert.equal(cancelStep("cancelling", true), "ignore");
});

test("Cancel of a form that made nothing just closes", () => {
  assert.equal(cancelStep("form", false), "close");
});
