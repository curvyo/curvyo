// The recovery code's page rules (`specs/yccg-cloud` criteria 31 to 33, ux-notes 17): the greyed
// reasons in order, the one Restore my devices entry, the make form's two steps, the cut-off line
// and the once-per-session link schedule.
import assert from "node:assert/strict";
import { test } from "node:test";

import { recoveryFocusStep } from "../src/lib/changeFocus.ts";
import {
  type MakeFacts,
  type MakeWords,
  codeFieldLine,
  endSave,
  escapeMake,
  linkDue,
  linkKey,
  linkRunKey,
  makeReason,
  openMake,
  partlyShown,
  pendingLinks,
  restoreEntry,
  startSave,
  toStep1,
  toStep2,
  typed,
} from "../src/lib/recoveryCode.ts";

const WORDS: MakeWords = { useWss: "Use a wss:// address.", signIn: "Sign in to make a recovery code.", frozen: "Frozen.", notConnected: "Not connected." };
const OK: MakeFacts = { plainGroup: false, online: true, access: null, frozen: false };

test("Make is allowed when connected and nothing refuses it", () => {
  assert.equal(makeReason(OK, WORDS), "");
});

test("the greyed reasons come in the order of the table", () => {
  const both = { ...OK, plainGroup: true, frozen: true, online: false, access: { kind: "login-required", reason: "x" } };
  assert.equal(makeReason(both, WORDS), WORDS.useWss);
  assert.equal(makeReason({ ...both, plainGroup: false }, WORDS), WORDS.signIn);
  assert.equal(makeReason({ ...both, plainGroup: false, access: { kind: "account-disabled", reason: "Account disabled" } }, WORDS), "Account disabled");
  assert.equal(makeReason({ ...both, plainGroup: false, access: null }, WORDS), WORDS.frozen);
  assert.equal(makeReason({ ...both, plainGroup: false, access: null, frozen: false }, WORDS), WORDS.notConnected);
});

test("Restore my devices is one entry: the account row, My devices, or none on a desktop or in a group", () => {
  const base = { desktop: false, inGroup: false, signedIn: true, accountLinked: true };
  assert.equal(restoreEntry(base), "account");
  assert.equal(restoreEntry({ ...base, accountLinked: false }), "devices");
  assert.equal(restoreEntry({ ...base, signedIn: false }), "devices");
  assert.equal(restoreEntry({ ...base, inGroup: true }), "none");
  assert.equal(restoreEntry({ ...base, desktop: true }), "none");
});

test("step 1 to step 2 hides the screen's code check and Back shows the same code", () => {
  const form = openMake("7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE", false);
  const two = typed(toStep2(form), "abc");
  assert.equal(two.step, 2);
  assert.equal(two.typed, "abc");
  const back = toStep1(two);
  assert.equal(back.step, 1);
  assert.equal(back.code, form.code);
  assert.equal(back.typed, "");
});

test("a retyped code that differs keeps its text, says so and saves nothing", () => {
  const form = typed(toStep2(openMake("CODE", false)), "wrong");
  const { form: after, go } = startSave(form, false, "No match.");
  assert.equal(go, false);
  assert.equal(after.error, "No match.");
  assert.equal(after.typed, "wrong");
  assert.equal(after.saving, false);
});

test("a matching code starts the save, and a failed save keeps the same code for the retry", () => {
  const form = typed(toStep2(openMake("CODE", true)), "code");
  const started = startSave(form, true, "No match.");
  assert.equal(started.go, true);
  assert.equal(started.form.saving, true);
  assert.equal(startSave(started.form, true, "x").go, false, "no second save while one runs");
  const failed = endSave(started.form, false, "Not saved: not connected. This code does not work until it is saved.");
  assert.ok(failed);
  assert.equal(failed.code, "CODE");
  assert.equal(failed.saving, false);
  assert.match(failed.error, /^Not saved/);
  assert.equal(endSave(started.form, true, ""), null, "done: the form closes and the code is dropped");
});

test("Escape is Back in step 2, closes in step 1 and does nothing while saving", () => {
  assert.equal(escapeMake(openMake("C", false)), null);
  assert.equal(escapeMake(toStep2(openMake("C", false)))?.step, 1);
  const saving = { ...toStep2(openMake("C", false)), saving: true };
  assert.equal(escapeMake(saving), saving);
  assert.equal(toStep1(saving), saving);
});

test("the cut-off line shows only while a synced workspace of the group has no line of this device", () => {
  assert.equal(partlyShown(true, 2, 1), true);
  assert.equal(partlyShown(true, 2, 2), false);
  assert.equal(partlyShown(false, 2, 0), false);
  assert.equal(partlyShown(true, 0, 0), false);
});

test("a record is linked once per account and session", () => {
  const done = new Set<string>([linkKey("aa", "acct")]);
  assert.deepEqual(pendingLinks(["aa", "bb"], done, "acct"), ["bb"]);
  assert.deepEqual(pendingLinks(["aa"], done, "other"), ["aa"]);
  assert.deepEqual(pendingLinks([], done, "acct"), []);
});

import { restoreStep } from "../src/lib/restoreSteps.ts";

test("a restore joins the browser's group once the group add is done, ends when the keys are dropped", () => {
  assert.deepEqual(restoreStep("reading", false, 0, 1000), { kind: "wait" });
  assert.deepEqual(restoreStep("group", false, 0, 1000), { kind: "wait" });
  assert.deepEqual(restoreStep("workspaces", false, 0, 1000), { kind: "join" });
  assert.deepEqual(restoreStep("workspaces", true, 0, 1000), { kind: "wait" });
  assert.deepEqual(restoreStep("done", true, 2, 1000), { kind: "end", waiting: 2 });
  assert.deepEqual(restoreStep("failed", false, 0, 1000), { kind: "fail", timeout: false });
});

test("no answer before the group add in 30 seconds is a timeout; after it is not", () => {
  assert.deepEqual(restoreStep("group", false, 0, 30_001), { kind: "fail", timeout: true });
  assert.deepEqual(restoreStep("group", true, 0, 30_001), { kind: "wait" });
});

test("the line under the code field names a foreign character, else a 27th character", () => {
  assert.equal(codeFieldLine({ count: 4, foreign: "Not a recovery code character: U" }, "Too long."), "Not a recovery code character: U");
  assert.equal(codeFieldLine({ count: 27, foreign: "" }, "Too long."), "Too long.");
  assert.equal(codeFieldLine({ count: 26, foreign: "" }, "Too long."), "");
});

test("the step 2 field keeps the caret it is given and Back drops it", () => {
  const two = typed(toStep2(openMake("7KQD2-M9X4P-TRVH3-N8CWA-JF6BYE", false)), "18Z10-1G76R-8", 9);
  assert.equal(two.typed, "18Z10-1G76R-8");
  assert.equal(two.caret, 9);
  assert.equal(toStep1(two).caret, 0);
});

test("held backup records are linked at Link, once per session and after a new code, never signed out", () => {
  const on = { signedIn: true, linked: true, online: true, room: "ab", codes: ["c1"] };
  const first = linkRunKey(on);
  assert.notEqual(first, "");
  assert.equal(linkDue(first, ""), true, "once per session: the first key");
  assert.equal(linkDue(first, first), false, "not again for the same records");
  assert.equal(linkDue(linkRunKey({ ...on, codes: ["c2"] }), first), true, "a new code");
  assert.equal(linkRunKey({ ...on, signedIn: false }), "");
  assert.equal(linkRunKey({ ...on, linked: false }), "", "an unlinked group: Link to my account first");
  assert.equal(linkRunKey({ ...on, online: false }), "");
  assert.equal(linkDue("", first), false);
  assert.equal(linkRunKey({ ...on, codes: ["b", "a"] }), linkRunKey({ ...on, codes: ["a", "b"] }));
});

test("the focus goes back to Make or New when the form closes or a Remove took the code out", () => {
  const idle = { open: false, removing: false, leaving: false, rows: 1, refused: false, pending: false };
  assert.equal(recoveryFocusStep({ ...idle, open: true }, idle).focus, true);
  assert.equal(recoveryFocusStep({ ...idle, removing: true, pending: true }, { ...idle, rows: 0 }).focus, true);
  assert.equal(recoveryFocusStep({ ...idle, removing: true, pending: true }, { ...idle, refused: true }).focus, false, "refused: the line stays");
  assert.equal(recoveryFocusStep({ ...idle, removing: true, leaving: true }, { ...idle, leaving: true, rows: 0 }).focus, false, "Leave goes on");
  assert.equal(recoveryFocusStep(idle, idle).focus, false);
});
