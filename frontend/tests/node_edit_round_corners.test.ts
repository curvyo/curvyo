// Run with `npm test`. The Round corners sentences of `src/lib/nodeEditText.ts`
// (`specs/0172-node-edit-overhaul` criteria 90 to 93, UX notes 20, D15).

import assert from "node:assert/strict";
import { test } from "node:test";

import { centreFieldStep } from "../src/lib/centreLinesText.ts";
import { CORNER_ROUND_DEFAULT_MM, operationBarOpen, cornerLimitedReadout, cornerRoundField, cornerRoundNoticeText, cornerRoundReadoutParts, readoutIsWarning, roundCornersTooltipNote } from "../src/lib/nodeEditText.ts";

const counts = { rounded: 0, limited: 0, smallestLimitedMm: 0, tooShort: 0, notCorners: 0, shapesSkipped: 0 };

test("the field opens at 2 mm and ranges from 0.01 to 1000 mm on a log track", () => {
  const field = cornerRoundField(false);
  assert.equal(CORNER_ROUND_DEFAULT_MM, 2);
  assert.equal(field.min, 0.01);
  assert.equal(field.max, 1000);
  assert.equal(field.log, true);
});

test("Chamfer relabels the field Distance and renames it, the number stays one field", () => {
  assert.equal(cornerRoundField(false).label, "Radius");
  assert.equal(cornerRoundField(false).name, "Corner radius, millimetres");
  assert.equal(cornerRoundField(true).label, "Distance");
  assert.equal(cornerRoundField(true).name, "Chamfer distance, millimetres");
  assert.equal(cornerRoundField(true).key, cornerRoundField(false).key);
});

test("the field steps 0.1 mm, Shift 1, Ctrl 0.01", () => {
  const field = cornerRoundField(false);
  assert.equal(centreFieldStep(field, 2, 1, "normal"), 2.1);
  assert.equal(centreFieldStep(field, 2, 1, "coarse"), 3);
  assert.equal(centreFieldStep(field, 2, 1, "fine"), 2.01);
});

test("the readout counts the corners and the plural follows the number", () => {
  assert.deepEqual(cornerRoundReadoutParts({ ...counts, rounded: 4 }, false), ["Rounds 4 corners"]);
  assert.deepEqual(cornerRoundReadoutParts({ ...counts, rounded: 1 }, false), ["Rounds 1 corner"]);
  assert.deepEqual(cornerRoundReadoutParts({ ...counts, rounded: 4 }, true), ["Chamfers 4 corners"]);
});

test("a reduced radius is a warning item with the smallest value and the count", () => {
  const limited = { ...counts, rounded: 4, limited: 2, smallestLimitedMm: 3.2 };
  assert.equal(cornerLimitedReadout(limited, false), "Radius limited to 3.2 mm at 2 corners");
  assert.equal(cornerLimitedReadout(limited, true), "Distance limited to 3.2 mm at 2 corners");
  assert.equal(cornerLimitedReadout({ ...limited, limited: 1 }, false), "Radius limited to 3.2 mm at 1 corner");
  assert.equal(cornerLimitedReadout(counts, false), null);
  assert.ok(readoutIsWarning("Radius limited to 3.2 mm at 2 corners"));
  assert.ok(readoutIsWarning("Distance limited to 5 mm at 4 corners"));
  assert.ok(!readoutIsWarning("Rounds 4 corners"));
});

test("the items come in the order of the UX notes", () => {
  const all = { rounded: 4, limited: 2, smallestLimitedMm: 3.2, tooShort: 1, notCorners: 3, shapesSkipped: 2 };
  assert.deepEqual(cornerRoundReadoutParts(all, false), ["Rounds 4 corners", "Radius limited to 3.2 mm at 2 corners", "1 corner too short", "3 not corners", "2 shapes skipped (not paths)"]);
  assert.deepEqual(cornerRoundReadoutParts({ ...counts, rounded: 1, tooShort: 2, shapesSkipped: 1 }, false), ["Rounds 1 corner", "2 corners too short", "1 shape skipped (not a path)"]);
});

test("with nothing to round the single item says so", () => {
  assert.deepEqual(cornerRoundReadoutParts({ ...counts, notCorners: 2 }, false), ["Nothing to round"]);
});

test("a clean Apply has no notice; a limit and skipped items are named", () => {
  assert.equal(cornerRoundNoticeText({ ...counts, rounded: 4 }, false), null);
  assert.equal(
    cornerRoundNoticeText({ rounded: 4, limited: 2, smallestLimitedMm: 3.2, tooShort: 1, notCorners: 3, shapesSkipped: 0 }, false),
    "Radius limited to 3.2 mm at 2 corners. Skipped: 1 corner too short, 3 not corners.",
  );
});

test("the opener says why it is dimmed", () => {
  assert.equal(roundCornersTooltipNote(false), "Select a corner node.");
  assert.equal(roundCornersTooltipNote(true), "Rounds or chamfers the selected corners.");
});

test("the canvas context menu is gated off while any operation bar is open (criterion 98, D12)", () => {
  const none = { simplify: false, smartSimplify: false, smallPaths: false, roundCorners: false };
  assert.equal(operationBarOpen(none), false);
  for (const bar of ["simplify", "smartSimplify", "smallPaths", "roundCorners"] as const) {
    assert.equal(operationBarOpen({ ...none, [bar]: true }), true, bar);
  }
});
