// The third UX pass of b4a (`specs/yccg-cloud/plan.md` "b4a UX fixes, third pass"): the page's
// decisions as pure rules. The hooks and components that call them are covered by `tsc` only.
import assert from "node:assert/strict";
import { test } from "node:test";

import { focusAfterCodeOnlyForm, focusAfterLeave } from "../src/lib/changeFocus.ts";
import { ownGroupWithCodes, sessionNeeded, withoutCodeNotices } from "../src/lib/recoveryCode.ts";
import { JOINED_STATUS_MS, quietNotConnected, restoreOpenerHidden } from "../src/lib/restoreSteps.ts";

test("N1: the own row takes the focus when the code-only form closes by a restore, not by Cancel", () => {
  assert.equal(focusAfterCodeOnlyForm(true, false, true), "own-row");
  assert.equal(focusAfterCodeOnlyForm(true, false, false), "", "Cancel or Escape: the button gets it");
  assert.equal(focusAfterCodeOnlyForm(true, true, true), "", "still open");
  assert.equal(focusAfterCodeOnlyForm(false, false, true), "", "was not open");
});

test("N4: Add device takes the focus after Leave, not after a removal by another device", () => {
  assert.equal(focusAfterLeave(true, false, false), "add");
  assert.equal(focusAfterLeave(true, false, true), "", "removed: the alert and its OK");
  assert.equal(focusAfterLeave(false, false, false), "");
  assert.equal(focusAfterLeave(true, true, false), "");
});

test("N6: the opener is not drawn while a restore runs or has just joined; the status leaves after 5 s", () => {
  assert.equal(restoreOpenerHidden(true, ""), true);
  assert.equal(restoreOpenerHidden(false, "This browser joined your devices."), true);
  assert.equal(restoreOpenerHidden(false, ""), false);
  assert.equal(JOINED_STATUS_MS, 5_000);
  assert.equal(quietNotConnected("Not connected.", "Not connected.", true), true);
  assert.equal(quietNotConnected("Not connected.", "Not connected.", false), false);
  assert.equal(quietNotConnected("Use a wss:// address.", "Not connected.", true), false, "other reasons stay");
  assert.equal(quietNotConnected("", "", true), false);
});

test("m5: a recovery code is no line of the workspace history; the code belongs to the maker's group", () => {
  const notices = [
    { kind: "nowAdmin", member: "cc" },
    { kind: "adminRemoved", member: "cc" },
    { kind: "rotationPending", member: "cc" },
    { kind: "nowAdmin", member: "dd" },
    { kind: "oneAdmin" },
  ];
  assert.deepEqual(withoutCodeNotices(notices, ["cc"]), [{ kind: "nowAdmin", member: "dd" }, { kind: "oneAdmin" }]);
  assert.deepEqual(withoutCodeNotices(notices, []), notices);
  assert.deepEqual(ownGroupWithCodes(["aa", "bb"], ["cc", "aa"]), ["aa", "bb", "cc"]);
});

test("N2: the desktop's account view carries the login mode, so the browser's rule greys Make there too", () => {
  assert.equal(sessionNeeded({ login: "required", signedIn: false, graceRunning: false }), true);
  assert.equal(sessionNeeded({ login: "required", signedIn: true, graceRunning: false }), false);
});
