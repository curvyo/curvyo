// `specs/yccg-cloud` c1 fix round 6 (UX pass 6): N27, a tab without the device lock draws the saved
// group without presence or state words (it has no connection of the group).
import assert from "node:assert/strict";
import { test } from "node:test";

import { quietSavedView, tabGroupView } from "../src/lib/restoreSteps.ts";

const saved = {
  room: "ab",
  stateWord: "Offline",
  rows: [
    { member: "", label: "W1", seen: "Offline", own: true, details: [{ name: "P1", state: "Offline, 1 change waiting" }] },
    { member: "c4", label: "navi", seen: "Not seen yet", own: false, details: [{ name: "P1", state: "Not seen yet" }] },
    { member: "d5", label: "W2", seen: "Browser, Not seen yet", own: false },
  ],
};

test("N27: the other tab's saved group says nothing of presence, state or Offline", () => {
  const quiet = quietSavedView(saved);
  assert.equal(quiet.stateWord, "");
  assert.deepEqual(
    quiet.rows.map((row) => row.seen),
    ["", "", ""],
  );
  assert.deepEqual(
    quiet.rows.flatMap((row) => row.details.map((d) => d.state)),
    ["", ""],
  );
  assert.deepEqual(
    quiet.rows.map((row) => row.label),
    ["W1", "navi", "W2"],
    "the devices stay drawn",
  );
  assert.equal(saved.stateWord, "Offline", "the saved view is not changed in place");
});

test("N27: the tab holding the device draws its live group unchanged", () => {
  const live = { ...saved, stateWord: "" };
  assert.equal(tabGroupView("mine", live, quietSavedView(saved)), live);
  assert.equal(tabGroupView("other", null, quietSavedView(saved))?.rows[1].seen, "");
});
