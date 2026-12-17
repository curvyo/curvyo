// b4b UX third pass, M3: while a return from the provider waits for the account's answer the page
// asks again, with a growing, capped wait, and stops when the return was dealt with.

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  RETURN_RECHECK_MAX_MS,
  RETURN_RECHECK_MIN_MS,
  returnRecheckDue,
  returnRecheckWaitMs,
} from "../src/lib/returnRecheck.ts";

test("the wait doubles from the first to the cap and never gives up", () => {
  assert.equal(returnRecheckWaitMs(0), RETURN_RECHECK_MIN_MS);
  assert.equal(returnRecheckWaitMs(1), 2 * RETURN_RECHECK_MIN_MS);
  assert.equal(returnRecheckWaitMs(2), 4 * RETURN_RECHECK_MIN_MS);
  assert.equal(returnRecheckWaitMs(40), RETURN_RECHECK_MAX_MS);
  assert.equal(returnRecheckWaitMs(-3), RETURN_RECHECK_MIN_MS);
  // 5 s (the check's own timeout) is not the end: a ninth attempt still waits, it is not dropped.
  assert.ok(returnRecheckWaitMs(8) <= RETURN_RECHECK_MAX_MS);
});

test("a check is asked only while a return waits and the account has not answered", () => {
  assert.equal(returnRecheckDue(true, false), true);
  assert.equal(returnRecheckDue(true, true), false);
  assert.equal(returnRecheckDue(false, false), false);
  assert.equal(returnRecheckDue(false, true), false);
});
