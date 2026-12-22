// Start in this browser (`specs/yccg-cloud/ux-notes.md` 19, criterion 133): the slot's one control,
// the return, the cloud's word on it, the retry, and what the founding ends with.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type ActReturn, ACT_PATH, afterConfirmed, confirmedBody, readActReturn, readActStart, readConfirmed } from "../src/lib/freshActs.ts";
import { focusAfterFounding, foundingEnd, pairFounds } from "../src/lib/founding.ts";
import {
  CONFIRMED_MS,
  type Retry,
  type SlotFacts,
  firstOf,
  hereReturn,
  keepRetry,
  noGroupReason,
  openConfirmStep,
  pressStep,
  retryStep,
  slotOf,
  startHereOffered,
} from "../src/lib/startHere.ts";

const ADA = { providerId: "keycloak", name: "ada" };
const GROUP = "ab".repeat(16);
const OLD = { rooms: 1, bytes: 9, lastWrite: 0, backups: 0, groups: [] as string[] };
const facts = (over: Partial<SlotFacts> = {}): SlotFacts => ({
  desktop: false,
  signedIn: true,
  inGroup: false,
  groupKnown: true,
  linkedGroup: null,
  old: null,
  deviceTab: "mine",
  restoring: false,
  ...over,
});

test("133a: the slot holds exactly one control for every row of 19.1", () => {
  assert.equal(slotOf(facts()), "start-here");
  assert.equal(slotOf(facts({ old: OLD })), "start-empty");
  assert.equal(slotOf(facts({ linkedGroup: GROUP })), "restore");
  assert.equal(slotOf(facts({ linkedGroup: GROUP, old: OLD })), "restore");
  // absent: signed out (login off has no session), the desktop, in a group, its own group not read
  for (const over of [{ signedIn: false }, { desktop: true }, { inGroup: true }, { groupKnown: false }]) {
    assert.equal(slotOf(facts(over)), "none", JSON.stringify(over));
    assert.equal(slotOf(facts({ ...over, linkedGroup: GROUP })), "none", JSON.stringify(over));
  }
  // absent: the account has not answered or could not be read
  assert.equal(slotOf(facts({ linkedGroup: undefined, old: undefined })), "none");
  assert.equal(slotOf(facts({ old: undefined })), "none");
  // absent: a restore or a Join runs
  assert.equal(slotOf(facts({ restoring: true })), "none");
  // another tab is the device: greyed; not known yet: absent
  assert.equal(slotOf(facts({ deviceTab: "other" })), "other-tab");
  assert.equal(slotOf(facts({ deviceTab: "pending" })), "none");
  assert.deepEqual((["start-here", "other-tab", "start-empty", "restore", "none"] as const).map(startHereOffered), [true, true, false, false, false]);
});

test("133a: an open confirm stays until the account names a group or an old space", () => {
  assert.equal(openConfirmStep(facts()), "stay");
  assert.equal(openConfirmStep(facts({ linkedGroup: undefined, old: undefined })), "stay");
  assert.equal(openConfirmStep(facts({ linkedGroup: GROUP })), "linked");
  assert.equal(openConfirmStep(facts({ old: OLD })), "empty");
  assert.equal(openConfirmStep(facts({ inGroup: true })), "close");
  assert.equal(openConfirmStep(facts({ signedIn: false })), "close");
});

test("the nine words of #found= are read; a damaged one is failed, never done", () => {
  for (const word of ["done", "other-account", "not-fresh", "linked", "full", "failed", "unreachable", "incomplete"]) {
    assert.deepEqual(readActReturn(`#found=${word}&provider=test`), { act: "found", outcome: word, provider: "test", wait: 0 });
  }
  assert.equal(readActReturn("#found=throttled&provider=test&wait=240")?.wait, 240);
  for (const damaged of ["#found=", "#found=Done", "#found=done%20", "#found=deleted", "#found=throttled&wait=x"]) {
    assert.equal(readActReturn(damaged)?.outcome, "failed", damaged);
  }
  assert.equal(readActReturn("#start-over=linked")?.outcome, "failed", "linked is this act's word only");
});

const back = (outcome: string): ActReturn => ({ act: "found", outcome, provider: "test", wait: 0 });

test("133c: a done never founds by itself, it asks the cloud, and only where a founding could follow", () => {
  assert.deepEqual(hereReturn(back("done"), facts()), { do: "ask" });
  assert.deepEqual(hereReturn(back("done"), facts({ signedIn: false })), { do: "none" });
  assert.deepEqual(hereReturn(back("done"), facts({ inGroup: true })), { do: "none" });
  assert.deepEqual(hereReturn(back("done"), facts({ linkedGroup: undefined, old: undefined })), { do: "none" });
  assert.deepEqual(hereReturn(back("done"), facts({ linkedGroup: GROUP })), { do: "linked" });
  assert.deepEqual(hereReturn(back("done"), facts({ old: OLD })), { do: "empty" });
});

test("M1: a done in a tab that is not the device asks nothing, says so, and keeps a retry that asks the cloud", () => {
  const other = facts({ deviceTab: "other" });
  assert.deepEqual(hereReturn(back("done"), other), { do: "other-tab" });
  // Where nothing could be founded in the device tab either, the other rules stay.
  assert.deepEqual(hereReturn(back("done"), { ...other, inGroup: true }), { do: "none" });
  assert.deepEqual(hereReturn(back("done"), { ...other, linkedGroup: GROUP }), { do: "linked" });
  assert.deepEqual(hereReturn(back("done"), { ...other, old: OLD }), { do: "empty" });
  assert.deepEqual(hereReturn(back("done"), { ...other, linkedGroup: undefined, old: undefined }), { do: "none" });
  assert.deepEqual(hereReturn(back("done"), { ...other, deviceTab: "pending" }), { do: "none" });
  // The press after the other tab closed asks: it never founds without the cloud's 200, so a crafted
  // address there founds nothing.
  assert.equal(pressStep({ kind: "ask", who: ADA }, 5, ADA), "ask");
  for (const answer of ["none", "signedOut", "notConnected", "failed"] as const) {
    assert.notEqual(afterConfirmed("found", answer), "found", answer);
  }
  assert.equal(pressStep({ kind: "ask", who: ADA }, 5, { ...ADA, name: "ben" }), "confirm", "bound to its person");
});

test("S1: a not-started line keeps the button while the account's answer is unread, not once it says otherwise", () => {
  assert.equal(slotOf(facts({ linkedGroup: undefined, old: undefined }), true), "start-here");
  assert.equal(slotOf(facts({ old: undefined }), true), "start-here");
  assert.equal(slotOf(facts({ groupKnown: false }), true), "start-here", "the lock came: the saved group is read");
  assert.equal(slotOf(facts({ linkedGroup: undefined, old: undefined, deviceTab: "other" }), true), "other-tab");
  assert.equal(slotOf(facts({ linkedGroup: GROUP }), true), "restore");
  assert.equal(slotOf(facts({ old: OLD }), true), "start-empty");
  assert.equal(slotOf(facts({ linkedGroup: undefined, old: OLD }), true), "none");
  for (const over of [{ signedIn: false }, { desktop: true }, { inGroup: true }, { restoring: true }]) {
    assert.equal(slotOf(facts({ ...over, linkedGroup: undefined, old: undefined }), true), "none", JSON.stringify(over));
  }
});

test("S2: the greyed reason names the control the slot holds", () => {
  assert.equal(firstOf("start-here"), "start-here");
  assert.equal(firstOf("other-tab"), "start-here");
  assert.equal(firstOf("restore"), "restore");
  assert.equal(firstOf("start-empty"), "restore", "state S shows Restore my devices too");
  assert.equal(firstOf("none"), "");
});

test("every other outcome is a line; linked shows what the account holds", () => {
  assert.deepEqual(hereReturn(back("incomplete"), facts()), { do: "alert", alert: { kind: "incomplete" } });
  assert.deepEqual(hereReturn(back("full"), facts()), { do: "alert", alert: { kind: "full", hasOld: false } });
  assert.deepEqual(hereReturn(back("not-fresh"), facts()), { do: "alert", alert: { kind: "notFresh", provider: "test" } });
  assert.deepEqual(hereReturn(back("failed"), facts()), { do: "alert", alert: { kind: "failed" } });
  assert.deepEqual(hereReturn(back("linked"), facts({ linkedGroup: GROUP })), { do: "linked" });
  assert.deepEqual(hereReturn(back("linked"), facts({ old: OLD })), { do: "empty" });
  assert.deepEqual(hereReturn(back("linked"), facts({ inGroup: true, linkedGroup: GROUP })), { do: "none" });
  assert.deepEqual(hereReturn(back("linked"), facts()), { do: "alert", alert: { kind: "failed" } });
});

test("the cloud's answer to the question: 200 with ok founds, nothing else does", () => {
  assert.equal(readConfirmed(200, '{"ok":true}'), "confirmed");
  for (const text of ["", "{}", "null", "<html>", '{"ok":"true"}']) {
    assert.equal(readConfirmed(200, text), "failed", text);
  }
  assert.equal(readConfirmed(409, '{"error":"none"}'), "none");
  assert.equal(readConfirmed(401, '{"error":"signed-out"}'), "signedOut");
  for (const status of [0, 502, 503, 504]) {
    assert.equal(readConfirmed(status, '{"error":"busy"}'), "notConnected");
  }
  assert.equal(readConfirmed(404, '{"error":"not-found"}'), "failed");
  assert.equal(confirmedBody("start-over"), '{"act":"start-over"}');

  assert.equal(afterConfirmed("found", "confirmed"), "found");
  assert.equal(afterConfirmed("start-over", "confirmed"), "found");
  assert.equal(afterConfirmed("found", "none"), "incomplete");
  assert.equal(afterConfirmed("start-over", "none"), "quiet");
  for (const act of ["found", "start-over"] as const) {
    assert.equal(afterConfirmed(act, "signedOut"), "signed-out");
    assert.equal(afterConfirmed(act, "notConnected"), "retry");
    assert.equal(afterConfirmed(act, "failed"), "failed");
  }
});

const signedIn = (who: { providerId: string; name: string }) => ({ signedIn: true as const, provider: "Keycloak", admin: false, ...who });
const SIGNED_OUT = { signedIn: false as const, providers: [] };

test("133b: a retry founds within 5 minutes of the confirmation, else the confirm opens", () => {
  const confirmed: Retry = { kind: "confirmed", at: 1000, who: ADA };
  assert.equal(pressStep({ kind: "none" }, 5, ADA), "confirm");
  assert.equal(pressStep({ kind: "ask", who: ADA }, 5, ADA), "ask");
  assert.equal(pressStep(confirmed, 1000, ADA), "found");
  assert.equal(pressStep(confirmed, 1000 + CONFIRMED_MS - 1, ADA), "found");
  assert.equal(pressStep(confirmed, 1000 + CONFIRMED_MS, ADA), "confirm");
  assert.equal(pressStep(confirmed, 999, ADA), "confirm", "a clock set back");
});

test("R1: the retry is the confirming account's: another account's press opens the confirm", () => {
  const confirmed: Retry = { kind: "confirmed", at: 1000, who: ADA };
  assert.equal(pressStep(confirmed, 1001, { ...ADA, name: "ben" }), "confirm");
  assert.equal(pressStep(confirmed, 1001, { ...ADA, providerId: "other" }), "confirm");
  assert.equal(pressStep(confirmed, 1001, null), "confirm", "signed out");
  assert.equal(pressStep({ kind: "ask", who: ADA }, 1001, { ...ADA, name: "ben" }), "confirm");
});

test("R1: the retry is forgotten once the page reads another account or none, not while it is unread", () => {
  for (const retry of [{ kind: "confirmed", at: 1000, who: ADA }, { kind: "ask", who: ADA }] as Retry[]) {
    assert.equal(keepRetry(retry, signedIn(ADA)), true);
    assert.equal(keepRetry(retry, null), true, "no answer says nothing of the person");
    assert.equal(keepRetry(retry, SIGNED_OUT), false);
    assert.equal(keepRetry(retry, signedIn({ ...ADA, name: "ben" })), false);
  }
  assert.equal(keepRetry({ kind: "none" }, SIGNED_OUT), true, "nothing to forget");
});

test("R1: before it founds again the page asks the cloud who is signed in now", () => {
  assert.equal(retryStep(ADA, signedIn(ADA)), "found");
  assert.equal(retryStep(ADA, signedIn({ ...ADA, name: "ben" })), "other");
  assert.equal(retryStep(ADA, SIGNED_OUT), "other");
  assert.equal(retryStep(ADA, null), "retry", "no answer founds nothing");
});

test("133e: the race lost by Start in this browser drops the group, by Start over keeps it", () => {
  assert.equal(foundingEnd("found", "linked-account"), "drop");
  assert.equal(foundingEnd("start-over", "linked-account"), "keep");
  for (const act of ["found", "start-over"] as const) {
    assert.equal(foundingEnd(act, "done"), "linked");
    assert.equal(foundingEnd(act, "linked-room"), "keep");
    assert.equal(foundingEnd(act, "store"), "keep");
  }
  assert.equal(focusAfterFounding({ kind: "failed" }, "found"), "[data-start-here]");
  assert.equal(focusAfterFounding({ kind: "linked", word: "store" }, "found"), "[data-account-link]");
  assert.equal(focusAfterFounding({ kind: "no-answer" }, "found"), "[data-account-link]");
  assert.equal(focusAfterFounding({ kind: "linked", word: "done" }, "found"), "");
  assert.equal(focusAfterFounding({ kind: "linked", word: "linked-account" }, "found"), "");
  // S1: the group could not be dropped, so the browser keeps it: as a lost Start over.
  assert.equal(focusAfterFounding({ kind: "kept", word: "linked-account" }, "found"), "[data-leave-own]");
});

test("the start: its path, 409 linked and full without an old space", () => {
  assert.equal(ACT_PATH.found, "/api/account/found");
  assert.deepEqual(readActStart("Keycloak", false, 409, '{"error":"linked"}'), { kind: "linked" });
  assert.deepEqual(readActStart("Keycloak", false, 409, '{"error":"full"}'), { kind: "alert", alert: { kind: "full", hasOld: false } });
});

test("133a, 44a: the greyed reason names the action only while it is offered", () => {
  assert.equal(noGroupReason(true, "start", "pair"), "start");
  assert.equal(noGroupReason(false, "start", "pair"), "pair");
});

test("S5: Pair in a browser founds no group: it needs one that is not hidden", () => {
  assert.equal(pairFounds({ desktop: false, group: false, hidden: false }), "refuse");
  assert.equal(pairFounds({ desktop: false, group: true, hidden: true }), "refuse", "a founding that is not finished");
  assert.equal(pairFounds({ desktop: false, group: true, hidden: false }), "add");
  assert.equal(pairFounds({ desktop: true, group: false, hidden: false }), "found");
  assert.equal(pairFounds({ desktop: true, group: true, hidden: false }), "add");
});
