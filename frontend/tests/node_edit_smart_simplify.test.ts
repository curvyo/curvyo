// Run with `npm test`. The Smart simplify fields and sentences of `src/lib/nodeEditText.ts`
// (`specs/0172-node-edit-overhaul` criteria 61, 63, 68, 73, 76, 79).

import assert from "node:assert/strict";
import { test } from "node:test";

import { centreFieldParse, centreFieldPosition, centreFieldValueAt } from "../src/lib/centreLinesText.ts";
import {
  SMART_AMOUNT_FIELD,
  SMART_ANGLE_FIELD,
  SMART_DEFAULT_ANGLE,
  SMART_DEFAULT_PERCENT,
  type SmartReadoutFacts,
  cornersRemovedReadout,
  readoutIsWarning,
  smartAmountMax,
  smartNodesField,
  smartNoticeText,
  smartReadoutParts,
  smartTooltipNote,
} from "../src/lib/nodeEditText.ts";

const FACTS: SmartReadoutFacts = {
  working: false,
  tooFew: false,
  onlyCorners: false,
  cornerDegrees: 35,
  nodesBefore: 240,
  nodesAfter: 168,
  maxDeviationMm: 0.12,
  reachableNodes: 40,
  floorNodes: 40,
  cornersRemoved: 0,
  unchanged: 0,
};

test("the amount opens at 30 % on a 0 to 100 track and the angle at 35 degrees from 5 to 90", () => {
  assert.equal(SMART_DEFAULT_PERCENT, 30);
  assert.equal(SMART_DEFAULT_ANGLE, 35);
  assert.equal(SMART_AMOUNT_FIELD.min, 0);
  assert.equal(SMART_AMOUNT_FIELD.max, 100);
  assert.equal(SMART_ANGLE_FIELD.min, 5);
  assert.equal(SMART_ANGLE_FIELD.max, 90);
  assert.equal(centreFieldValueAt(SMART_AMOUNT_FIELD, 0.3, "normal"), 30);
  // a typed angle is clamped to the range
  assert.equal(centreFieldParse(SMART_ANGLE_FIELD, "200"), 90);
});

test("the Nodes field runs from the fewest nodes to all of them and keeps a track on a 4-node path", () => {
  const field = smartNodesField(240, 3);
  assert.equal(field.min, 3);
  assert.equal(field.max, 240);
  assert.equal(centreFieldPosition(field, 240), 1);
  // 4 closed nodes: only 3 or 4 are possible, the track still has a width
  const small = smartNodesField(4, 3);
  assert.deepEqual([small.min, small.max], [3, 4]);
  // a path that cannot go below its own size
  const flat = smartNodesField(3, 3);
  assert.ok(flat.max > flat.min);
});

test("the slider stops at the reachable maximum", () => {
  assert.equal(smartAmountMax(240, 40), (200 / 240) * 100);
  assert.equal(smartAmountMax(240, 0), 100);
  assert.equal(smartAmountMax(0, 0), 100);
  // one of 4 nodes reaches 25 %
  assert.equal(smartAmountMax(4, 3), 25);
});

test("the readout names nodes, deviation and the reachable maximum", () => {
  assert.deepEqual(smartReadoutParts(FACTS), ["Nodes 240 to 168", "Max deviation 0.120 mm"]);
  assert.deepEqual(smartReadoutParts({ ...FACTS, floorNodes: 3 }), ["Nodes 240 to 168", "Max deviation 0.120 mm", "Reaches 40 nodes (crossing)"]);
  assert.deepEqual(smartReadoutParts({ ...FACTS, cornersRemoved: 2, nodesAfter: 3, reachableNodes: 3, floorNodes: 3 }), ["Nodes 240 to 3", "Max deviation 0.120 mm", "2 corners had to be removed."]);
  assert.deepEqual(smartReadoutParts({ ...FACTS, unchanged: 2 }), ["Nodes 240 to 168", "Max deviation 0.120 mm", "2 unchanged"]);
});

test("0 %, a short path and a working order have one sentence each", () => {
  assert.deepEqual(smartReadoutParts({ ...FACTS, nodesAfter: 240 }), ["Nothing to do"]);
  assert.deepEqual(smartReadoutParts({ ...FACTS, tooFew: true }), ["Too few nodes to reduce."]);
  assert.deepEqual(smartReadoutParts({ ...FACTS, working: true }), ["Working…"]);
});

test("a polygon of corners says so with the angle", () => {
  const parts = smartReadoutParts({ ...FACTS, onlyCorners: true, cornerDegrees: 25, nodesBefore: 12, nodesAfter: 12 });
  assert.deepEqual(parts, ["Nothing to do", "All nodes are corners at 25°."]);
});

test("the corner sentence is singular and plural", () => {
  assert.equal(cornersRemovedReadout(0), null);
  assert.equal(cornersRemovedReadout(1), "1 corner had to be removed.");
  assert.equal(cornersRemovedReadout(2), "2 corners had to be removed.");
});

test("a clean Apply has no notice; skipped items and removed corners are named", () => {
  const clean = { unchanged: 0, locked: 0, hidden: 0, notPaths: 0, cornersRemoved: 0 };
  assert.equal(smartNoticeText(clean), null);
  assert.equal(smartNoticeText({ ...clean, cornersRemoved: 2 }), "2 corners had to be removed");
  assert.equal(smartNoticeText({ ...clean, locked: 1 }), "1 locked skipped");
  assert.equal(smartNoticeText({ ...clean, cornersRemoved: 2, unchanged: 1, locked: 1 }), "2 corners had to be removed, 1 unchanged, 1 locked skipped");
});

test("the tooltip gives the reason when dimmed", () => {
  assert.equal(smartTooltipNote(false), "Select a path.");
  assert.equal(smartTooltipNote(true), "Removes a share of the nodes, corners kept.");
  assert.equal(smartNodesField(168, 3).unit, "");
  assert.equal(readoutIsWarning("2 corners had to be removed."), true);
  assert.equal(readoutIsWarning("Nodes 240 to 168"), false);
});

test("a square of corners shows only the more specific sentence, not the corner count too", () => {
  const parts = smartReadoutParts({ ...FACTS, onlyCorners: true, cornerDegrees: 35, cornersRemoved: 1, nodesBefore: 4, nodesAfter: 4 });
  assert.ok(parts.includes("All nodes are corners at 35°."));
  assert.ok(!parts.some((part) => part.includes("had to be removed")));
});

test("corners that had to go are counted when not every node is a corner", () => {
  const parts = smartReadoutParts({ ...FACTS, onlyCorners: false, cornersRemoved: 1 });
  assert.ok(parts.includes("1 corner had to be removed."));
});
