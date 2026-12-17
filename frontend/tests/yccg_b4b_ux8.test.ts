// UX review b4b pass 8: two tabs are one device (criterion 39). Only the tab holding the device
// lock restores, joins or founds; the rule is one pure helper.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type DeviceTab, deviceTabOnAnswer, deviceTabRule } from "../src/lib/restoreSteps.ts";

const LOCKS: DeviceTab[] = ["mine", "other", "pending"];
const BOOLS = [false, true];

test("M1: every combination of lock, stored record, drawn group and running join", () => {
  for (const lock of LOCKS) {
    for (const stored of BOOLS) {
      for (const drawn of BOOLS) {
        for (const joining of BOOLS) {
          const rule = deviceTabRule({ lock, stored, drawn, joining });
          const label = JSON.stringify({ lock, stored, drawn, joining });
          if (lock !== "mine") {
            // Greyed, refused, and a stored record answers "paired already" as before pass 7's fix.
            assert.equal(rule.offered, false, label);
            assert.equal(rule.retry, "paired", label);
            assert.equal(rule.reason, lock === "other" ? "other-tab" : "", label);
          } else if (joining) {
            assert.deepEqual(rule, { offered: false, reason: "", retry: "paired" }, label);
          } else {
            assert.equal(rule.reason, "", label);
            assert.equal(rule.offered, !drawn, label);
            assert.equal(rule.retry, drawn ? "paired" : "restore", label);
          }
        }
      }
    }
  }
});

test("M1: the tab holding the lock that just failed a join (record gone or not drawn) restores again", () => {
  assert.deepEqual(deviceTabRule({ lock: "mine", stored: true, drawn: false, joining: false }), {
    offered: true,
    reason: "",
    retry: "restore",
  });
});

test("minors 1 and 2: a refused lock shows other and waits in line, a granted one is the device", () => {
  assert.deepEqual(deviceTabOnAnswer(true), { tab: "mine", queue: false });
  assert.deepEqual(deviceTabOnAnswer(false), { tab: "other", queue: true });
});
