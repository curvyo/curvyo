// What a cloud that requires a login makes a device do (`specs/yccg-cloud/ux-notes.md` 15.3 to
// 15.5): the views' states, the ask-again rule, the grace line's turn into an alert and the
// announce-once memory.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  ACCESS_RETRY_MS,
  GRACE_ALERT_MS,
  accessAskDue,
  forgetAnnouncements,
  graceIsAlert,
  readAccess,
  readAccessKind,
  readGrace,
  rememberAnnounced,
  wasAnnounced,
} from "../src/lib/cloudAccess.ts";
import { endedStep } from "../src/lib/endedRunner.ts";

test("the three refusals are read by the word of the view, anything else is none", () => {
  assert.equal(readAccessKind("login-required"), "login-required");
  assert.equal(readAccessKind("account-disabled"), "account-disabled");
  assert.equal(readAccessKind("needs-newer"), "needs-newer");
  assert.equal(readAccessKind(""), null);
  assert.equal(readAccessKind("deleted"), null);
  assert.equal(readAccessKind(undefined), null);
});

test("an access view carries its words, a damaged one is none", () => {
  const shown = readAccess({ kind: "login-required", word: "Login required", state: "Login required, 2 changes waiting", line: "L", signInAgain: true });
  assert.deepEqual(shown, {
    kind: "login-required",
    word: "Login required",
    state: "Login required, 2 changes waiting",
    line: "L",
    signInAgain: true,
  });
  assert.equal(readAccess(null), null);
  assert.equal(readAccess({ kind: "other", word: "x", line: "y" }), null);
  assert.equal(readAccess({ kind: "login-required" }), null);
  assert.equal(readAccess("login-required"), null);
});

test("the grace is a positive end and the desktop's line", () => {
  assert.deepEqual(readGrace({ end: 1799798400, line: "x" }), { end: 1799798400, line: "x" });
  assert.deepEqual(readGrace({ end: 5 }), { end: 5, line: "" });
  assert.equal(readGrace({ end: 0, line: "" }), null);
  assert.equal(readGrace(null), null);
  assert.equal(readGrace({ line: "x" }), null);
});

test("the grace line turns into an alert 7 days before the end", () => {
  const end = 1_799_798_400;
  const endMs = end * 1000;
  assert.equal(graceIsAlert(end, endMs - GRACE_ALERT_MS - 1), false);
  assert.equal(graceIsAlert(end, endMs - GRACE_ALERT_MS), true);
  assert.equal(graceIsAlert(end, endMs - 1000), true);
});

test("a refused device asks again at focus and after ten minutes, a device that was not refused never", () => {
  assert.equal(accessAskDue(null, 99_999_999, true), false);
  assert.equal(accessAskDue(1000, 1000 + ACCESS_RETRY_MS - 1, false), false);
  assert.equal(accessAskDue(1000, 1000 + ACCESS_RETRY_MS, false), true);
  assert.equal(accessAskDue(1000, 1001, true), true);
});

test("a background runner the cloud refused is asked again slowly, other ends as before", () => {
  assert.equal(endedStep("refused", true, "login-required"), "retry-slow");
  assert.equal(endedStep("refused", false, "account-disabled"), "retry-slow");
  assert.equal(endedStep("refused", true, "needs-newer"), "retry-slow");
  assert.equal(endedStep("refused", true, ""), "retry");
  assert.equal(endedStep("deleted", true, ""), "write-off");
  assert.equal(endedStep("deleted", true), "write-off");
});

test("an announcement is made once and forgotten on request", () => {
  forgetAnnouncements();
  assert.equal(wasAnnounced("a"), false);
  rememberAnnounced("a");
  assert.equal(wasAnnounced("a"), true);
  assert.equal(wasAnnounced("b"), false);
  forgetAnnouncements();
  assert.equal(wasAnnounced("a"), false);
});

test("criterion 59 d: on another site a login refusal never says Sign in", async () => {
  const { onOtherSite } = await import("../src/lib/cloudAccess.ts");
  const refused = { kind: "login-required" as const, word: "Login required", state: "Login required", line: "Sign in ...", signInAgain: true };
  const shown = onOtherSite(refused, true, "This cloud requires a login. Link your devices to your account at cloud.lan. Your work stays on this device.");
  assert.equal(shown?.signInAgain, false);
  assert.ok(!shown?.line.includes("Sign in"));
  assert.equal(onOtherSite(refused, false, "x"), refused, "the cloud's own origin keeps its line");
  const newer = { ...refused, kind: "needs-newer" as const };
  assert.equal(onOtherSite(newer, true, "x"), newer);
});
