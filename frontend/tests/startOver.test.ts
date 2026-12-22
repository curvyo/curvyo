// Start over and the old cloud space (`specs/yccg-cloud/ux-notes.md` 17.7, 17.8; criteria 32c, 32d):
// the `old` of the account answer, the two fragments, the cloud's answers to the starts, which
// control shows when and what a return asks of the page.
import assert from "node:assert/strict";
import { test } from "node:test";

import { alertOfReturn, readActReturn, readActStart } from "../src/lib/freshActs.ts";
import {
  FOUND_MS,
  LINK_READ_MS,
  focusAfterFounding,
  foundReason,
  foundResult,
  foundStep,
  foundingLinked,
  linkedByFounding,
  reuseFounded,
} from "../src/lib/founding.ts";
import {
  type ReturnFacts,
  type ShownFacts,
  accountHasSpace,
  continuationShown,
  continuationState,
  oldRowShown,
  readOldSpace,
  returnStep,
  startOverOffered,
  stateS,
} from "../src/lib/startOver.ts";

const OLD = { rooms: 2, bytes: 120000, lastWrite: 1797235200, backups: 1, groups: [] as string[] };
const GROUP = "ab".repeat(16);

test("the old space of the account answer: none, damaged, and the four numbers", () => {
  const body = (old: string) => `{"rooms":3,"bytes":5,"linked_group":null,"backups":[]${old}}`;
  assert.equal(readOldSpace(body(`,"old":null`)), null);
  assert.equal(readOldSpace(body("")), null);
  assert.deepEqual(readOldSpace(body(`,"old":{"rooms":2,"bytes":120000,"last_write":1797235200,"backups":1}`)), OLD);
  assert.deepEqual(readOldSpace(body(`,"old":{"rooms":0,"bytes":9,"last_write":0,"backups":2}`)), { rooms: 0, bytes: 9, lastWrite: 0, backups: 2, groups: [] });
  assert.equal(readOldSpace(body(`,"old":false`)), undefined);
  assert.equal(readOldSpace(body(`,"old":{"rooms":-1,"bytes":1,"last_write":0,"backups":0}`)), undefined);
  assert.equal(readOldSpace(body(`,"old":{"rooms":1,"bytes":1}`)), undefined);
  assert.equal(readOldSpace("not json"), undefined);
});

test("every outcome word of each fragment is read, with its provider and wait", () => {
  for (const word of ["done", "other-account", "not-fresh", "full", "failed", "unreachable", "incomplete"]) {
    assert.deepEqual(readActReturn(`#start-over=${word}&provider=keycloak`), { act: "start-over", outcome: word, provider: "keycloak", wait: 0 });
  }
  for (const word of ["deleted", "other-account", "not-fresh", "failed", "unreachable", "incomplete"]) {
    assert.deepEqual(readActReturn(`#delete-old=${word}&provider=keycloak`), { act: "delete-old", outcome: word, provider: "keycloak", wait: 0 });
  }
  assert.deepEqual(readActReturn("#start-over=throttled&provider=keycloak&wait=240"), {
    act: "start-over",
    outcome: "throttled",
    provider: "keycloak",
    wait: 240,
  });
});

test("a fragment that is not ours is none; a damaged one is failed, never done or deleted", () => {
  assert.equal(readActReturn(""), null);
  assert.equal(readActReturn("#delete=deleted&provider=keycloak"), null);
  assert.equal(readActReturn("#signin=ok"), null);
  assert.equal(readActReturn("#start-over=exploded")?.outcome, "failed");
  assert.equal(readActReturn("#start-over=throttled&wait=soon")?.outcome, "failed");
  // `full` is Start over's word only, `deleted` Delete old cloud space's only
  assert.equal(readActReturn("#delete-old=full")?.outcome, "failed");
  assert.equal(readActReturn("#start-over=deleted")?.outcome, "failed");
  assert.equal(readActReturn("#start-over=done&provider=Key%20Cloak")?.provider, "");
});

test("each outcome leaves its alert, done and deleted none", () => {
  const back = (outcome: string, extra = {}) => ({ act: "start-over" as const, outcome, provider: "keycloak", wait: 0, ...extra });
  assert.equal(alertOfReturn(back("done"), true), null);
  assert.equal(alertOfReturn(back("deleted"), true), null);
  assert.deepEqual(alertOfReturn(back("other-account"), true), { kind: "otherAccount" });
  assert.deepEqual(alertOfReturn(back("not-fresh"), true), { kind: "notFresh", provider: "keycloak" });
  assert.deepEqual(alertOfReturn(back("unreachable"), true), { kind: "unreachable", provider: "keycloak" });
  assert.deepEqual(alertOfReturn(back("throttled", { wait: 240 }), true), { kind: "throttled", wait: 240 });
  assert.deepEqual(alertOfReturn(back("incomplete"), true), { kind: "incomplete" });
  assert.deepEqual(alertOfReturn(back("full"), true), { kind: "full", hasOld: true });
  assert.deepEqual(alertOfReturn(back("full"), false), { kind: "full", hasOld: false });
  assert.deepEqual(alertOfReturn(back("failed"), true), { kind: "failed" });
});

const facts = (over: Partial<ReturnFacts> = {}): ReturnFacts => ({ signedIn: true, holdsGroup: false, deviceTab: "mine", linkedGroup: null, old: OLD, ...over });
const done = { act: "start-over" as const, outcome: "done", provider: "keycloak", wait: 0 };

test("a crafted #start-over=done founds nothing by itself: the page has to ask the cloud first", () => {
  // The address is typed, or opened by another site, in a signed-in browser without a group whose
  // account has nothing: there was no Start over, so there is nothing to ask about either.
  const crafted = readActReturn("#start-over=done&provider=keycloak");
  assert.ok(crafted);
  assert.deepEqual(returnStep(crafted, facts({ old: null })), { alert: null, step: "none" });
  // With an old space the step is a question to the cloud, never the founding.
  assert.deepEqual(returnStep(crafted, facts()), { alert: null, step: "ask" });
});

test("start over done asks only where a founding could follow", () => {
  assert.deepEqual(returnStep(done, facts()), { alert: null, step: "ask" });
  assert.equal(returnStep(done, facts({ holdsGroup: true })).step, "none");
  assert.equal(returnStep(done, facts({ linkedGroup: GROUP })).step, "none");
  assert.equal(returnStep(done, facts({ linkedGroup: undefined })).step, "none");
  assert.equal(returnStep(done, facts({ signedIn: false })).step, "none");
  assert.equal(returnStep(done, facts({ old: undefined })).step, "none");
});

test("M1: a done in a tab that is not the device says so where a founding could follow, and asks nothing", () => {
  const other = { deviceTab: "other" as const };
  assert.deepEqual(returnStep(done, facts(other)), { alert: null, step: "other-tab" });
  for (const over of [{ holdsGroup: true }, { linkedGroup: GROUP }, { linkedGroup: undefined }, { signedIn: false }, { old: null }, { deviceTab: "pending" as const }]) {
    assert.equal(returnStep(done, facts({ ...other, ...over })).step, "none", JSON.stringify(over));
  }
});

test("deleted while the account still names an old space is the failed sentence", () => {
  const deleted = { act: "delete-old" as const, outcome: "deleted", provider: "keycloak", wait: 0 };
  assert.deepEqual(returnStep(deleted, facts({ old: null })), { alert: null, step: "none" });
  assert.deepEqual(returnStep(deleted, facts()), { alert: { kind: "failed" }, step: "none" });
  const notFresh = { ...deleted, outcome: "not-fresh" };
  assert.deepEqual(returnStep(notFresh, facts()), { alert: { kind: "notFresh", provider: "keycloak" }, step: "none" });
  assert.equal(returnStep({ ...done, outcome: "failed" }, facts()).step, "none");
});

test("the cloud's answers to a start", () => {
  const go = JSON.stringify({ location: "https://login.example/auth?x=1" });
  assert.deepEqual(readActStart("Keycloak", true, 200, go), { kind: "go", location: "https://login.example/auth?x=1" });
  assert.deepEqual(readActStart("Keycloak", true, 200, JSON.stringify({ location: "javascript:alert(1)" })), { kind: "alert", alert: { kind: "failed" } });
  assert.deepEqual(readActStart("Keycloak", true, 401, '{"error":"signed-out"}'), { kind: "signedOut" });
  assert.deepEqual(readActStart("Keycloak", true, 409, '{"error":"none"}'), { kind: "none" });
  assert.deepEqual(readActStart("Keycloak", true, 409, '{"error":"full"}'), { kind: "alert", alert: { kind: "full", hasOld: true } });
  assert.deepEqual(readActStart("Keycloak", false, 409, '{"error":"full"}'), { kind: "alert", alert: { kind: "full", hasOld: false } });
  assert.deepEqual(readActStart("Keycloak", true, 429, '{"outcome":"throttled","wait":240}'), { kind: "alert", alert: { kind: "throttled", wait: 240 } });
  assert.deepEqual(readActStart("Keycloak", true, 503, '{"outcome":"unreachable"}'), { kind: "alert", alert: { kind: "unreachable", provider: "Keycloak" } });
  assert.deepEqual(readActStart("Keycloak", true, 400, '{"error":"name"}'), { kind: "alert", alert: { kind: "failed" } });
  assert.deepEqual(readActStart("Keycloak", true, 503, '{"error":"busy"}'), { kind: "alert", alert: { kind: "failed" } });
  assert.deepEqual(readActStart("Keycloak", true, 404, '{"error":"not-found"}'), { kind: "alert", alert: { kind: "failed" } });
  assert.deepEqual(readActStart("Keycloak", true, 0, ""), { kind: "alert", alert: { kind: "notConnected" } });
});

const shown = (over: Partial<ShownFacts> = {}): ShownFacts => ({ desktop: false, signedIn: true, inGroup: false, linkedGroup: GROUP, old: null, ...over });

test("Start over shows for a browser in no group whose account has a current group, nowhere else", () => {
  assert.equal(startOverOffered(shown()), true);
  assert.equal(startOverOffered(shown({ inGroup: true })), false);
  assert.equal(startOverOffered(shown({ desktop: true })), false);
  assert.equal(startOverOffered(shown({ signedIn: false })), false);
  assert.equal(startOverOffered(shown({ linkedGroup: null })), false);
  assert.equal(startOverOffered(shown({ linkedGroup: undefined })), false);
  // an old space beside a current group (a second start over) still offers it
  assert.equal(startOverOffered(shown({ old: OLD })), true);
});

test("state S is an old space, no current group and no group here; Start over is not shown in it", () => {
  const s = shown({ linkedGroup: null, old: OLD });
  assert.equal(stateS(s), true);
  assert.equal(startOverOffered(s), false);
  assert.equal(continuationShown(s, false), true);
  assert.equal(stateS({ ...s, inGroup: true }), false);
  assert.equal(stateS({ ...s, old: null }), false);
  assert.equal(stateS({ ...s, desktop: true }), false);
  assert.equal(stateS({ ...s, linkedGroup: GROUP }), false);
});

test("the continuation stays as the retry while the group it founded is not yet the account's", () => {
  const s = shown({ linkedGroup: null, old: OLD, inGroup: true });
  assert.equal(continuationShown(s, false), false);
  assert.equal(continuationShown(s, true), true);
  assert.equal(continuationShown({ ...s, linkedGroup: GROUP }, true), false);
  assert.equal(continuationShown({ ...s, desktop: true }, true), false);
  assert.equal(continuationShown({ ...s, old: null }, true), false);
});

test("the old space row shows in any browser of the account while the cloud names one", () => {
  assert.equal(oldRowShown({ desktop: false, signedIn: true, old: OLD }), true);
  assert.equal(oldRowShown({ desktop: false, signedIn: true, old: null }), false);
  assert.equal(oldRowShown({ desktop: false, signedIn: true, old: undefined }), false);
  assert.equal(oldRowShown({ desktop: true, signedIn: true, old: OLD }), false);
  assert.equal(oldRowShown({ desktop: false, signedIn: false, old: OLD }), false);
});

test("the account's Restore row shows for a current group or an old space alone", () => {
  assert.equal(accountHasSpace(GROUP, null), true);
  assert.equal(accountHasSpace(null, OLD), true);
  assert.equal(accountHasSpace(null, null), false);
  assert.equal(accountHasSpace(undefined, undefined), false);
});

test("founding: waits for the first connection, fails on a refusal or after 30 s", () => {
  assert.equal(foundStep({ online: false, refused: false, elapsedMs: 0 }), "wait");
  assert.equal(foundStep({ online: true, refused: false, elapsedMs: 5 }), "online");
  assert.equal(foundStep({ online: false, refused: true, elapsedMs: 5 }), "fail");
  assert.equal(foundStep({ online: false, refused: false, elapsedMs: FOUND_MS }), "fail");
  assert.equal(foundReason({ refused: true, reach: "reachable" }), "store");
  assert.equal(foundReason({ refused: false, reach: "unreachable" }), "not-connected");
  assert.equal(foundReason({ refused: false, reach: "reachable" }), "timeout");
  assert.equal(linkedByFounding("done"), true);
  assert.equal(linkedByFounding("linked-account"), false);
  assert.equal(linkedByFounding(""), false);
});

test("the founding is started only when the keys are stored; a failed write sends no Link", () => {
  assert.deepEqual(foundResult(true), { kind: "started" });
  assert.deepEqual(foundResult(false), { kind: "failed", reason: "keys" });
});

test("a retry waits again for the group its failed founding made, unless the cloud refused it", () => {
  assert.equal(reuseFounded({ kept: true, attached: true, refused: false }), true);
  assert.equal(reuseFounded({ kept: true, attached: true, refused: true }), false);
  assert.equal(reuseFounded({ kept: true, attached: false, refused: false }), false);
  assert.equal(reuseFounded({ kept: false, attached: false, refused: false }), false);
});

const SHOWN = (over: Partial<ShownFacts> = {}): ShownFacts => ({ desktop: false, signedIn: true, inGroup: false, linkedGroup: null, old: OLD, ...over });

test("the old space names its old device groups, never anything else; a damaged list is no answer", () => {
  const body = (groups: string) =>
    `{"rooms":3,"bytes":5,"linked_group":null,"backups":[],"old":{"rooms":2,"bytes":9,"last_write":0,"backups":0${groups}}}`;
  assert.deepEqual(readOldSpace(body(`,"groups":["${GROUP}"]`))?.groups, [GROUP]);
  assert.deepEqual(readOldSpace(body(`,"groups":[]`))?.groups, []);
  assert.deepEqual(readOldSpace(body(""))?.groups, [], "an answer without the key names none");
  assert.equal(readOldSpace(body(`,"groups":["not a room"]`)), undefined);
  assert.equal(readOldSpace(body(`,"groups":"${GROUP}"`)), undefined);
  assert.equal(readOldSpace(body(`,"groups":[7]`)), undefined);
});

test("the founding holds Starting... from the press until it ends, whatever the new group already shows", () => {
  // Pressed in state S: busy at once.
  assert.equal(continuationState(SHOWN(), { running: true, founded: false }), "busy");
  // The group is attached (this browser is in a group now) but the link is not confirmed: still busy,
  // the button does not flash and the Link row stays away.
  assert.equal(continuationState(SHOWN({ inGroup: true }), { running: true, founded: false }), "busy");
  // Linked and read back: the hold is over and nothing of state S is left.
  assert.equal(continuationState(SHOWN({ inGroup: true, linkedGroup: GROUP }), { running: false, founded: true }), "none");
  // A failed founding: the button is the retry.
  assert.equal(continuationState(SHOWN({ inGroup: true }), { running: false, founded: true }), "button");
  // State S before any press.
  assert.equal(continuationState(SHOWN(), { running: false, founded: false }), "button");
  // Never on the desktop or signed out.
  assert.equal(continuationState(SHOWN({ desktop: true }), { running: true, founded: false }), "none");
  assert.equal(continuationState(SHOWN({ signedIn: false }), { running: true, founded: false }), "none");
});

test("the founding ends when the account names the group, or after 5 s of waiting", () => {
  assert.equal(foundingLinked(null, 0), false);
  assert.equal(foundingLinked(undefined, LINK_READ_MS - 1), false);
  assert.equal(foundingLinked(null, LINK_READ_MS), true);
  assert.equal(foundingLinked(GROUP, 0), true);
});

test("every end of the founding names its own focus, a linked one never the Link row", () => {
  assert.equal(focusAfterFounding({ kind: "linked", word: "done" }), "[data-recovery-open]");
  // A lost founding (b4b pass 4, minor 1): no Link button; Leave my devices takes the focus.
  assert.equal(focusAfterFounding({ kind: "linked", word: "linked-account" }), "[data-leave-own]");
  assert.equal(focusAfterFounding({ kind: "linked", word: "linked-room" }), "[data-account-link]");
  assert.equal(focusAfterFounding({ kind: "linked", word: "store" }), "[data-account-link]");
  assert.equal(focusAfterFounding({ kind: "failed" }), "[data-start-empty]");
  assert.equal(focusAfterFounding({ kind: "has-group" }), "");
  assert.equal(focusAfterFounding({ kind: "no-answer" }), "");
});
