// The second UX pass of b4a (`specs/yccg-cloud/plan.md` "b4a UX fixes, second pass"): the page's
// decisions as pure rules. The hooks and components that call them are covered by `tsc` only.
import assert from "node:assert/strict";
import { test } from "node:test";

import { ownRowFocus, recoveryFocusStep } from "../src/lib/changeFocus.ts";
import {
  ENTER_A_NAME,
  partlyShown,
  recoveryMemberIds,
  reasonWithSession,
  restoreOpenerReason,
  sessionNeeded,
} from "../src/lib/recoveryCode.ts";
import { quietRefusal, restoreKey, restoreWake } from "../src/lib/restoreSteps.ts";

const idle = { open: false, removing: false, leaving: false, rows: 1, refused: false, pending: false };

test("M1: the focus returns to Make after a Remove whichever of the removal flag and the row ends first", () => {
  // The row leaves while the removal still runs, the flag ends afterwards.
  let step = recoveryFocusStep(idle, { ...idle, removing: true });
  assert.deepEqual(step, { focus: false, pending: true });
  step = recoveryFocusStep({ ...idle, removing: true, pending: step.pending }, { ...idle, removing: true, rows: 0 });
  assert.deepEqual(step, { focus: true, pending: false });
  // The flag ends first, the row leaves with the group's next update.
  step = recoveryFocusStep({ ...idle, removing: true, pending: true }, { ...idle, removing: false });
  assert.deepEqual(step, { focus: false, pending: true });
  step = recoveryFocusStep({ ...idle, pending: true }, { ...idle, rows: 0 });
  assert.deepEqual(step, { focus: true, pending: false });
});

test("M1: a refused Remove, Leave and another device's removal do not move the focus", () => {
  assert.deepEqual(recoveryFocusStep({ ...idle, removing: true, pending: true }, { ...idle, refused: true }), { focus: false, pending: false });
  assert.deepEqual(recoveryFocusStep(idle, { ...idle, removing: true, leaving: true }), { focus: false, pending: false });
  assert.deepEqual(recoveryFocusStep(idle, { ...idle, rows: 0 }), { focus: false, pending: false }, "not mine");
  assert.deepEqual(recoveryFocusStep({ ...idle, open: true }, idle), { focus: true, pending: false }, "the form closed");
});

test("M1: after a restore the own row takes the focus once it exists and the person has not moved on", () => {
  const base = { pending: true, active: "body", targetExists: true, targetIsActive: false, targetIsDetails: false, elapsedMs: 100 } as const;
  assert.deepEqual(ownRowFocus(base), { focus: true, pending: true }, "body, row there: focus it, keep looking for the details button");
  assert.deepEqual(ownRowFocus({ ...base, targetExists: false }), { focus: false, pending: true }, "row not there yet");
  assert.deepEqual(ownRowFocus({ ...base, active: "other" }), { focus: false, pending: false }, "the person moved");
  assert.deepEqual(ownRowFocus({ ...base, active: "own-row", targetIsActive: true }), { focus: false, pending: true }, "on Leave, no details yet");
  assert.deepEqual(
    ownRowFocus({ ...base, active: "own-row", targetIsDetails: true }),
    { focus: true, pending: true },
    "the details button appeared: move from Leave to it",
  );
  assert.deepEqual(ownRowFocus({ ...base, active: "own-row", targetIsActive: true, targetIsDetails: true }), { focus: false, pending: false }, "done");
  assert.deepEqual(ownRowFocus({ ...base, elapsedMs: 20_000 }), { focus: false, pending: false }, "gives up");
  assert.deepEqual(ownRowFocus({ ...base, pending: false }), { focus: false, pending: false });
});

test("M3: a signed-out device of a login-required cloud after the grace cannot make a code", () => {
  assert.equal(sessionNeeded({ login: "required", signedIn: false, graceRunning: false }), true);
  assert.equal(sessionNeeded({ login: "required", signedIn: true, graceRunning: false }), false);
  assert.equal(sessionNeeded({ login: "required", signedIn: false, graceRunning: true }), false, "grace: still allowed");
  assert.equal(sessionNeeded({ login: "optional", signedIn: false, graceRunning: false }), false);
  assert.equal(sessionNeeded({ login: undefined, signedIn: false, graceRunning: false }), false, "no account block here");
  const words = "Sign in to make a recovery code.";
  assert.equal(reasonWithSession("", { plainGroup: false, needed: true }, words), words);
  assert.equal(reasonWithSession("Not connected.", { plainGroup: false, needed: true }, words), words, "before the later causes");
  assert.equal(reasonWithSession("Use a wss:// address.", { plainGroup: true, needed: true }, words), "Use a wss:// address.", "plain first");
  assert.equal(reasonWithSession("Not connected.", { plainGroup: false, needed: false }, words), "Not connected.");
});

test("M4: Restore my devices does not wait for a name; other reasons still grey it", () => {
  assert.equal(restoreOpenerReason(ENTER_A_NAME), "");
  assert.equal(restoreOpenerReason(""), "");
  assert.equal(restoreOpenerReason("Set a server address."), "Set a server address.");
  assert.equal(restoreOpenerReason("Cannot reach the server."), "Cannot reach the server.");
});

test("m2: the cut-off line is not drawn while the restore runs", () => {
  assert.equal(partlyShown(true, 2, 0, true), false, "running");
  assert.equal(partlyShown(true, 2, 0, false), true, "cut off after the run ended");
  assert.equal(partlyShown(true, 2, 0), true, "no run known: as before");
  assert.equal(partlyShown(false, 2, 0, false), false);
  assert.equal(partlyShown(true, 2, 2, false), false, "everything arrived");
});

test("m3: the not-admitted alert stays quiet while a restore runs or the cut-off line stands", () => {
  const text = "The server did not let this device in: it is not a participant of this workspace.";
  assert.equal(quietRefusal(text, text, { running: true, partly: false }), true);
  assert.equal(quietRefusal(text, text, { running: false, partly: true }), true);
  assert.equal(quietRefusal(text, text, { running: false, partly: false }), false);
  assert.equal(quietRefusal("Another alert.", text, { running: true, partly: true }), false, "other alerts are not ours");
  assert.equal(quietRefusal(text, "", { running: true, partly: false }), false, "words not loaded: nothing is swallowed");
});

test("m4: the rooms still to join start at once when the restore adds one or ends, not on the 30 s retry", () => {
  const a = restoreKey("workspaces", 2);
  const b = restoreKey("workspaces", 1);
  assert.equal(restoreWake(null, a, false), false, "before this browser is in its group nothing is dialled");
  assert.equal(restoreWake(a, a, true), false, "no change");
  assert.equal(restoreWake(a, b, true), true, "a room was added");
  assert.equal(restoreWake(b, restoreKey("done", 0), true), true, "the run ended");
  assert.equal(restoreWake(null, a, true), true, "first look after joining");
});

test("m7: the recovery members of my group are known by the devices list's recovery field", () => {
  assert.deepEqual([...recoveryMemberIds({ removed: false, recovery: [{ member: "aa" }] })], ["aa"]);
  assert.deepEqual([...recoveryMemberIds(undefined)], []);
  assert.deepEqual([...recoveryMemberIds({ removed: true, recovery: [{ member: "aa" }] })], []);
  assert.deepEqual([...recoveryMemberIds({ removed: false })], []);
});
