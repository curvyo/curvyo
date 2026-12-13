// Cancel of the Join field ends a running or refused join in the session (a4 UX review 3).
import assert from "node:assert/strict";
import { test } from "node:test";

import { cancelLeavesSession } from "../src/lib/joinPhase.ts";

test("Cancel leaves a join that runs and one that was refused", () => {
  for (const phase of ["connecting", "waiting", "downloading", "refused"]) {
    assert.equal(cancelLeavesSession(phase), true, phase);
  }
});

test("Cancel has nothing to leave without a join or after one finished", () => {
  for (const phase of ["", "done"]) {
    assert.equal(cancelLeavesSession(phase), false, phase);
  }
});
