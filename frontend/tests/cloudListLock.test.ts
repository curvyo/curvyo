// c1 review R3: a tab without the `curvyo-device` Web Lock opens no group workspace, so one
// workspace never gets two holders in one browser; its rows are greyed with the other-tab reason.

import assert from "node:assert/strict";
import { test } from "node:test";

import { lockedRowReason } from "../src/lib/cloudList.ts";

const OTHER = "Curvyo is open in another tab of this browser.";

test("a group workspace's row is greyed with the other-tab reason", () => {
  assert.equal(lockedRowReason({ place: "cloud" }, OTHER), OTHER);
  assert.equal(lockedRowReason({ place: "Receiving 2 of 5" }, OTHER), OTHER);
});

test("a workspace on this device only still opens", () => {
  assert.equal(lockedRowReason({ place: "device-only" }, OTHER), "");
});
