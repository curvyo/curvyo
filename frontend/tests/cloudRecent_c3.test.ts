// `specs/yccg-cloud` c3 (criteria 49 and 50, ux-notes 21.2, 21.3, 21.5): the rows' JSON, the hold
// while the pointer is over the list, the focus after Remove, a press and a row's state.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  RECENT_HOLD_MS,
  RecentHold,
  type RecentRow,
  focusAfterRemove,
  parseRecentRows,
  recentPress,
  recentRowState,
} from "../src/lib/cloudRecent.ts";

function row(document: string, name = "Lid"): RecentRow {
  return {
    document,
    workspace: "11".repeat(16),
    name,
    line: "Box job / Sides",
    tooltip: "",
    label: "",
    remove: `Remove ${name} from Recent`,
    path: ["Sides", name],
    file: ["Sides", `${name}.curvyo`],
  };
}

test("rows are read and malformed ones left out", () => {
  const json = JSON.stringify([row("aa"), { document: 1 }, "x"]);
  assert.deepEqual(parseRecentRows(json), [row("aa")]);
  assert.deepEqual(parseRecentRows("not json"), []);
});

test("arriving changes wait while the pointer is over the list, at most 10 s", () => {
  const hold = new RecentHold();
  assert.deepEqual(hold.look([row("aa")], false, false, 0), [row("aa")]);
  const arrived = [row("bb"), row("aa")];
  assert.deepEqual(hold.look(arrived, true, false, 1_000), [row("aa")], "held under the pointer");
  assert.equal(hold.holding(), true);
  assert.deepEqual(hold.look(arrived, true, false, 1_000 + RECENT_HOLD_MS - 1), [row("aa")]);
  assert.deepEqual(hold.look(arrived, true, false, 1_000 + RECENT_HOLD_MS), arrived, "at most 10 s");
  const removed = [row("bb")];
  assert.deepEqual(hold.look(removed, true, true, 20_000), removed, "an own change at once");
  assert.deepEqual(hold.look([row("cc")], false, false, 20_001), [row("cc")], "the pointer left");
});

test("after Remove the focus goes to the next row, else the previous, else the workspace list", () => {
  assert.deepEqual(focusAfterRemove(0, 3), { row: 0 });
  assert.deepEqual(focusAfterRemove(2, 3), { row: 1 });
  assert.equal(focusAfterRemove(0, 1), "workspaces");
});

test("a press opens the tree row, the workspace, or fetches its list first; a gone document opens the newest", () => {
  assert.equal(recentPress({ workspaceOpen: true, rowInTree: true, browser: true, listHere: true }).kind, "row");
  assert.equal(recentPress({ workspaceOpen: true, rowInTree: false, browser: false, listHere: true }).kind, "gone");
  assert.equal(recentPress({ workspaceOpen: false, rowInTree: false, browser: true, listHere: false }).kind, "fetch");
  assert.equal(recentPress({ workspaceOpen: false, rowInTree: false, browser: false, listHere: false }).kind, "workspace");
});

test("a row's state", () => {
  const base = { receiving: false, browser: true, here: false, reachable: true, arriving: false };
  assert.equal(recentRowState(base), "normal");
  assert.equal(recentRowState({ ...base, reachable: false }), "not-available-offline");
  assert.equal(recentRowState({ ...base, reachable: false, here: true }), "normal");
  assert.equal(recentRowState({ ...base, receiving: true }), "receiving");
  assert.equal(recentRowState({ ...base, browser: false, arriving: true }), "not-on-this-computer");
});
