// "Delete from server" of a shared workspace (`specs/yccg-cloud` ux-notes 7.4 and 7.5): the
// states of the control, the 400 ms guard, the 30 s answer, and when the deleted workspace goes
// local.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  DELETE_ANSWER_MS,
  DELETE_GUARD_MS,
  type DeleteState,
  IDLE,
  answered,
  cancel,
  guardPassed,
  openConfirm,
  sent,
  timedOut,
  wentLocal,
  askedHere,
} from "../src/lib/serverDelete.ts";

const TIMEOUT = "Could not delete Box job from the server: the server did not answer in time.";

test("the button opens the confirm; Cancel and Escape close it", () => {
  const open = openConfirm(IDLE);
  assert.equal(open.phase, "confirming");
  assert.equal(cancel(open).phase, "idle");
  assert.equal(cancel(IDLE).phase, "idle");
});

test("Delete ignores presses for 400 ms after the confirm opened", () => {
  assert.equal(DELETE_GUARD_MS, 400);
  assert.equal(guardPassed(1_000, 1_399), false);
  assert.equal(guardPassed(1_000, 1_400), true);
});

test("a refused request keeps the confirm and shows why; an accepted one waits", () => {
  const open = openConfirm(IDLE);
  const refused = sent(open, "Not connected. Try again when connected.", 5);
  assert.equal(refused.phase, "confirming");
  assert.equal(refused.error, "Not connected. Try again when connected.");
  const waiting = sent(open, "", 5);
  assert.equal(waiting.phase, "deleting");
  assert.equal(waiting.error, "");
});

test("no answer in 30 s: the failure with Try again, nothing deleted", () => {
  assert.equal(DELETE_ANSWER_MS, 30_000);
  const waiting = sent(openConfirm(IDLE), "", 1_000);
  assert.equal(timedOut(waiting, 30_999, TIMEOUT).phase, "deleting");
  const failed = timedOut(waiting, 31_000, TIMEOUT);
  assert.equal(failed.phase, "failed");
  assert.equal(failed.error, TIMEOUT);
  // Try again sends the request again from the failed state.
  assert.equal(sent(failed, "", 40_000).phase, "deleting");
});

test("the server's own answer: a failure sentence ends the wait, a deletion ends the control", () => {
  const waiting: DeleteState = sent(openConfirm(IDLE), "", 0);
  const failed = answered(waiting, "Could not delete Box job from the server: the server cannot store the deletion. Nothing was deleted.");
  assert.equal(failed.phase, "failed");
  assert.match(failed.error, /cannot store the deletion/);
  assert.equal(answered(waiting, "").phase, "deleting");
  assert.equal(answered(IDLE, "x").phase, "idle", "nothing was asked, nothing fails");
});

test("the device that asked goes local at once, another one on OK; each only once", () => {
  assert.equal(wentLocal(null, false, false), false);
  assert.equal(wentLocal({ requested: true }, false, false), true, "the requester needs no OK");
  assert.equal(wentLocal({ requested: false }, false, false), false, "the alert waits for OK");
  assert.equal(wentLocal({ requested: false }, true, false), true, "OK pressed");
  assert.equal(wentLocal({ requested: true }, false, true), false, "already done");
});

test("a deletion that arrives after the time-out is not the asker's: the alert with OK", () => {
  assert.equal(askedHere({ requested: true }, "deleting"), true);
  assert.equal(askedHere({ requested: true }, "failed"), false);
  assert.equal(askedHere({ requested: false }, "idle"), false);
  assert.equal(askedHere(null, "deleting"), false);
});
