// Acceptance tests of `specs/yccg-cloud` PR c1b "Start in this browser" for the rules the Account
// block decides: criteria 133 a (where it shows, greyed, absent), 133 b, c and e (a crafted
// `#found=done` or `#start-over=done` founds nothing without the cloud's 200; the answers of the
// confirmation), 32 d 1 (the return of Start over), 44a (the greyed reason). The exact words are in
// curvyo-ui-core's `acceptance_yccg_c1b_tester.rs`: the words module needs the wasm build, which
// this runner does not load. Written from the specification and the UX notes before the production
// code was read; the function names come from the modules' exports.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type Confirmed, afterConfirmed, readActReturn, readConfirmed } from "../src/lib/freshActs.ts";
import { hereReturn, noGroupReason, type SlotFacts, slotOf, startHereOffered } from "../src/lib/startHere.ts";
import { returnStep } from "../src/lib/startOver.ts";

/** A browser of a signed-in account with no group, no old space, the device tab, nothing running. */
const FIRST: SlotFacts = {
  desktop: false,
  signedIn: true,
  inGroup: false,
  groupKnown: true,
  linkedGroup: null,
  old: null,
  deviceTab: "mine",
  restoring: false,
};

// Criterion 133 a: the one case where the action shows, in the Account block's slot.
test("c133a the action is offered for a signed-in browser in no group on an account without groups or old space", () => {
  assert.equal(slotOf(FIRST), "start-here");
  assert.equal(startHereOffered(slotOf(FIRST)), true);
});

// Criterion 133 a: absent (not shown at all) in every other case of the rule.
test("c133a the action is absent with a desktop, signed out, in a group, unknown group, restoring, or an unanswered account", () => {
  const absent: Array<[string, Partial<SlotFacts>]> = [
    ["desktop", { desktop: true }],
    ["signed out", { signedIn: false }],
    ["browser holds a group", { inGroup: true }],
    ["own group not read yet", { groupKnown: false }],
    ["restore running in this tab", { restoring: true }],
    ["account has not answered", { linkedGroup: undefined }],
    ["old space not answered", { old: undefined }],
    ["device tab pending", { deviceTab: "pending" }],
  ];
  for (const [label, change] of absent) {
    const slot = slotOf({ ...FIRST, ...change });
    assert.equal(slot, "none", label);
    assert.equal(startHereOffered(slot), false, label);
  }
});

// Criterion 133 a: an account with a group has Restore my devices, never the action.
test("c133a an account that has a group shows Restore my devices and never Start in this browser", () => {
  const slot = slotOf({ ...FIRST, linkedGroup: "a1b2c3d4e5f60708" });
  assert.equal(slot, "restore");
  assert.notEqual(slot, "start-here");
});

// Criterion 133 a and 32 d 5: an account with an old space has the state S button, not this one.
test("c133a an account with an old cloud space shows Start with an empty cloud space and never this action", () => {
  const old = { rooms: 2, bytes: 1200, last_write: "2026-12-01", backups: 0 } as unknown as SlotFacts["old"];
  const slot = slotOf({ ...FIRST, old });
  assert.equal(slot, "start-empty");
  assert.equal(startHereOffered(slot), false);
});

// Criterion 133 a (greyed): another tab of this browser is the device, so the same control is greyed.
test("c133a another tab of this browser is the device: the action is greyed, still offered", () => {
  const slot = slotOf({ ...FIRST, deviceTab: "other" });
  assert.equal(slot, "other-tab");
  assert.equal(startHereOffered(slot), true);
});

// Criterion 133 b and c: a crafted `#found=done` in the address asks the cloud and founds nothing.
test("c133bc a crafted #found=done in a browser in no group asks the cloud and founds nothing without its 200", () => {
  const back = readActReturn("#found=done&provider=test");
  assert.ok(back, "the return was not read");
  assert.equal(back.act, "found");
  assert.equal(back.outcome, "done");
  const step = hereReturn(back, FIRST);
  assert.equal(step.do, "ask", "a crafted done did not ask the cloud");
  for (const answer of ["none", "signedOut", "notConnected", "failed"] as Confirmed[]) {
    assert.notEqual(afterConfirmed("found", answer), "found", answer);
  }
});

// Criterion 133 b and c: a crafted `#found=done` in a browser that holds a group does not ask.
test("c133bc a crafted #found=done in a browser that holds a group founds nothing and does not ask", () => {
  const back = readActReturn("#found=done&provider=test");
  assert.ok(back);
  const step = hereReturn(back, { ...FIRST, inGroup: true });
  assert.notEqual(step.do, "ask");
});

// Criterion 133 c and 32 d 1 (the return of Start over): a crafted `#start-over=done` with no old
// space asks nothing and founds nothing.
test("c32d1 a crafted #start-over=done with no old space founds nothing", () => {
  const back = readActReturn("#start-over=done&provider=test");
  assert.ok(back);
  const step = returnStep(back, { signedIn: true, holdsGroup: false, deviceTab: "mine", linkedGroup: null, old: null });
  assert.equal(step.step, "none");
  assert.equal(afterConfirmed("start-over", "none"), "quiet", "a done without an act was taken for one");
});

// Criterion 133 b (19.3, 19.5): the cloud's refusal after a done is the incomplete line; no answer
// is the retry; only the cloud's confirmation founds.
test("c133b the cloud's answers after a done: none is the incomplete line, no answer is the retry", () => {
  assert.equal(afterConfirmed("found", "none"), "incomplete");
  assert.equal(afterConfirmed("found", "notConnected"), "retry");
  assert.equal(afterConfirmed("found", "confirmed"), "found");
});

// Criterion 133 b: only the cloud's 200 is a confirmation; every other status answers something else.
test("c133b the confirmation's reader takes 200 as the only confirmation", () => {
  assert.equal(readConfirmed(200, '{"ok":true}'), "confirmed");
  assert.notEqual(readConfirmed(200, "not json"), "confirmed", "a 200 with a broken body was confirmed");
  for (const status of [400, 403, 404, 409, 429, 500, 0]) {
    assert.notEqual(readConfirmed(status, ""), "confirmed", String(status));
  }
});

// Criterion 44a: while the action is offered, the greyed reason names it; otherwise the pairing
// words stay for a browser that cannot start one.
test("c44a the greyed reason names the action while it is offered, and keeps the pairing words otherwise", () => {
  const pairing = "Pair this device from a desktop device first.";
  const first = "Press Start in this browser in the Share tab first.";
  assert.equal(noGroupReason(true, first, pairing), first);
  assert.equal(noGroupReason(false, first, pairing), pairing);
});
