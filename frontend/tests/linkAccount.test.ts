// Link to my account (`specs/yccg-cloud/ux-notes.md` 15.2, criterion 30): when the row shows and
// the path from the press to each answer of the relay.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  IDLE_LINK,
  LINK_ANSWER_MS,
  LINK_GUARD_MS,
  type LinkFacts,
  afterAsk,
  cancelLink,
  inOldGroup,
  isLinked,
  linkGuardPassed,
  linkShown,
  offersTryAgain,
  onLinkOutcome,
  onLinkTick,
  openLink,
} from "../src/lib/linkAccount.ts";

const GROUP = "6e".repeat(16);
const FACTS: LinkFacts = { signedIn: true, groupRoom: GROUP, linkedGroup: null };

test("the row shows for a signed-in browser whose group is not the account's", () => {
  assert.equal(linkShown(FACTS), true);
  assert.equal(linkShown({ ...FACTS, linkedGroup: "ab".repeat(16) }), true, "another group is linked: the cloud says no on the press");
});

test("the row never shows signed out, in no group or before the cloud answered (a signed-in desktop is as a browser, b3)", () => {
  assert.equal(linkShown({ ...FACTS, signedIn: false }), false);
  assert.equal(linkShown({ ...FACTS, groupRoom: "" }), false);
  assert.equal(linkShown({ ...FACTS, linkedGroup: undefined }), false);
});

test("a group that is the account's linked group is Linked and has no row", () => {
  const linked = { ...FACTS, linkedGroup: GROUP };
  assert.equal(isLinked(linked), true);
  assert.equal(linkShown(linked), false);
  assert.equal(isLinked({ ...linked, signedIn: false }), false);
  assert.equal(isLinked({ ...linked, groupRoom: "" }), false);
});

test("the button opens the confirm, Cancel closes it, the press asks the group", () => {
  const confirm = openLink(IDLE_LINK);
  assert.equal(confirm.phase, "confirm");
  assert.equal(cancelLink(confirm).phase, "idle");
  const linking = afterAsk("", true, 1000);
  assert.deepEqual(linking, { phase: "linking", alert: null, asked: 1000, settled: false });
  assert.equal(openLink(linking), linking, "a running link is not opened again");
  assert.equal(cancelLink(linking), linking, "a running link cannot be cancelled");
});

test("Link ignores presses within 400 ms of the confirm opening", () => {
  assert.equal(linkGuardPassed(1000, 1000 + LINK_GUARD_MS - 1), false);
  assert.equal(linkGuardPassed(1000, 1000 + LINK_GUARD_MS), true);
});

test("done settles the link and leaves no alert", () => {
  const linking = afterAsk("", true, 0);
  assert.deepEqual(onLinkOutcome(linking, "done"), { phase: "idle", alert: null, asked: null, settled: true });
});

test("the cloud's two noes and a store failure each keep their own alert", () => {
  const linking = afterAsk("", true, 0);
  for (const word of ["linked-room", "linked-account", "store"] as const) {
    const done = onLinkOutcome(linking, word);
    assert.equal(done.phase, "idle");
    assert.equal(done.alert, word);
    assert.equal(done.settled, false);
  }
});

test("an unknown or empty answer changes nothing, and an answer outside a running link is ignored", () => {
  const linking = afterAsk("", true, 0);
  assert.equal(onLinkOutcome(linking, ""), linking);
  assert.equal(onLinkOutcome(linking, "other"), linking);
  assert.equal(onLinkOutcome(IDLE_LINK, "done"), IDLE_LINK);
});

test("a link that is not connected says so at once, without asking", () => {
  assert.equal(afterAsk("", false, 0).alert, "not-connected");
  assert.equal(afterAsk("ended", true, 0).alert, "not-connected");
  assert.deepEqual(afterAsk("not-admin", true, 0), IDLE_LINK);
});

test("no answer in 30 s is the timeout alert", () => {
  const linking = afterAsk("", true, 1000);
  assert.equal(onLinkTick(linking, 1000 + LINK_ANSWER_MS - 1), linking);
  const late = onLinkTick(linking, 1000 + LINK_ANSWER_MS);
  assert.equal(late.alert, "timeout");
  assert.equal(late.phase, "idle");
  assert.equal(onLinkTick(IDLE_LINK, 9_999_999), IDLE_LINK);
});

test("only the failures that may pass offer Try again", () => {
  assert.equal(offersTryAgain("store"), true);
  assert.equal(offersTryAgain("timeout"), true);
  assert.equal(offersTryAgain("not-connected"), true);
  assert.equal(offersTryAgain("linked-room"), false);
  assert.equal(offersTryAgain("linked-account"), false);
  assert.equal(offersTryAgain("founding-lost"), false);
});

test("the next press clears the last alert", () => {
  const failed = onLinkOutcome(afterAsk("", true, 0), "store");
  assert.equal(openLink(failed).alert, null);
});

test("a browser of an old group reads as before Start over: no Link row, offered nothing (UX review b4b M1)", () => {
  const old = { ...FACTS, linkedGroup: "cd".repeat(16), oldGroups: [GROUP] };
  assert.equal(inOldGroup(old), true);
  assert.equal(linkShown(old), false, "the old group still acts for the account");
  assert.equal(isLinked(old), false, "no cascade of its rooms as the account's current ones");
  // The account has no current group (state S, restored with the old code): still no Link row.
  assert.equal(linkShown({ ...old, linkedGroup: null }), false);
  // Another group's id, no group, a signed-out page: nothing changes.
  assert.equal(inOldGroup({ ...old, oldGroups: ["ef".repeat(16)] }), false);
  assert.equal(linkShown({ ...old, oldGroups: ["ef".repeat(16)] }), true);
  assert.equal(inOldGroup({ ...old, signedIn: false }), false);
  assert.equal(inOldGroup({ ...old, groupRoom: "" }), false);
  // A group that is the account's current one is linked, not old.
  assert.equal(inOldGroup({ ...old, linkedGroup: GROUP }), false);
});

test("the founding's refusal shows in the Link row although no press of the row asked for it", () => {
  for (const word of ["linked-room", "linked-account", "store"]) {
    // The founding's `linked-account` is its own alert: the browser lost the race to another's group.
    const alert = word === "linked-account" ? "founding-lost" : word;
    assert.deepEqual(onLinkOutcome(IDLE_LINK, word, true), { phase: "idle", alert, asked: null, settled: false });
    assert.equal(onLinkOutcome(IDLE_LINK, word), IDLE_LINK, "without a founding an unasked answer is ignored");
  }
  assert.equal(onLinkOutcome(IDLE_LINK, "done", true), IDLE_LINK, "done is the founding's own link, not a row's");
  assert.equal(onLinkOutcome(IDLE_LINK, "", true), IDLE_LINK);
});
