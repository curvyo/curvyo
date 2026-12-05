// Run with `npm test`. The Remove small paths sentences of `src/lib/nodeEditText.ts`
// (`specs/0172-node-edit-overhaul` criteria 47, 48, 55).

import assert from "node:assert/strict";
import { test } from "node:test";

import { centreFieldStep } from "../src/lib/centreLinesText.ts";
import { SMALL_PATHS_DEFAULT_MM, SMALL_PATHS_FIELD, lockedOrHiddenReadout, smallPathsNoticeText, smallPathsReadout, smallPathsTooltipNote } from "../src/lib/nodeEditText.ts";

test("the field opens at 0.5 mm and ranges from 0.001 to 1000 mm on a log track", () => {
  assert.equal(SMALL_PATHS_DEFAULT_MM, 0.5);
  assert.equal(SMALL_PATHS_FIELD.min, 0.001);
  assert.equal(SMALL_PATHS_FIELD.max, 1000);
  assert.equal(SMALL_PATHS_FIELD.log, true);
});

test("the readout counts what goes, or says nothing is under the limit", () => {
  assert.equal(smallPathsReadout(14, 212, 0.5), "Removes 14 of 212 paths");
  assert.equal(smallPathsReadout(1, 1, 0.5), "Removes 1 of 1 path");
  assert.equal(smallPathsReadout(0, 212, 0.5), "Nothing smaller than 0.500 mm");
});

test("locked or hidden objects are a second readout item only above zero", () => {
  assert.equal(lockedOrHiddenReadout(0), null);
  assert.equal(lockedOrHiddenReadout(3), "3 locked or hidden skipped");
});

test("a clean Apply has no notice; skipped items and a removed group are named", () => {
  assert.equal(smallPathsNoticeText({ lockedOrHidden: 0, groupsEmptied: 0 }), null);
  assert.equal(smallPathsNoticeText({ lockedOrHidden: 3, groupsEmptied: 0 }), "3 locked or hidden skipped");
  assert.equal(smallPathsNoticeText({ lockedOrHidden: 0, groupsEmptied: 1 }), "1 empty group removed");
  assert.equal(smallPathsNoticeText({ lockedOrHidden: 2, groupsEmptied: 2 }), "2 locked or hidden skipped, 2 empty groups removed");
});

test("the tooltip gives the reason when dimmed", () => {
  assert.equal(smallPathsTooltipNote(false), "Select objects, or Select all (Ctrl+A) first.");
  assert.equal(smallPathsTooltipNote(true), "Deletes selected paths smaller than a size.");
});

test("the Smaller than field steps 0.1 mm, Shift 1, Ctrl 0.01 (ux-notes 6.4)", () => {
  assert.equal(centreFieldStep(SMALL_PATHS_FIELD, 0.5, 1, "normal"), 0.6);
  assert.equal(centreFieldStep(SMALL_PATHS_FIELD, 0.5, 1, "coarse"), 1.5);
  assert.equal(centreFieldStep(SMALL_PATHS_FIELD, 0.5, 1, "fine"), 0.51);
});
