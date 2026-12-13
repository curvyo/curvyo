// A background runner that ends because the server deleted its room is written off, not retried
// every 30 s for ever (architect review R2).
import assert from "node:assert/strict";
import { test } from "node:test";

import { endedStep } from "../src/lib/endedRunner.ts";

test("a deleted room is written off once the list can be written, and never retried", () => {
  assert.equal(endedStep("deleted", true), "write-off");
  assert.equal(endedStep("deleted", false), "wait");
});

test("every other end is retried as before", () => {
  for (const ended of ["", "refused", "removed", "left"]) {
    assert.equal(endedStep(ended, true), "retry");
    assert.equal(endedStep(ended, false), "retry");
  }
});
