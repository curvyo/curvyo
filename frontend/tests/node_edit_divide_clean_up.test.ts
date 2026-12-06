// Run with `npm test`. The texts of Insert nodes, Delete keep shape and Clean up
// (`specs/0172-node-edit-overhaul` criteria 85 to 87, 98, ux-notes 19, 23.3).

import assert from "node:assert/strict";
import { test } from "node:test";

import {
  CLEAN_UP_NOTHING,
  DIVIDE_RANGE,
  cleanUpNoticeText,
  divideRefusalText,
  insertNodesNote,
  keepShapeKeyName,
  keepShapeNoticeText,
} from "../src/lib/nodeEditText.ts";

test("the Divide into field takes 2 to 20 and says why it refuses", () => {
  assert.deepEqual(DIVIDE_RANGE, { min: 2, max: 20 });
  assert.equal(divideRefusalText("invalid:number"), "Enter a whole number from 2 to 20");
  assert.equal(divideRefusalText("invalid:range"), "Enter a whole number from 2 to 20");
  assert.equal(divideRefusalText("ok"), null);
});

test("Insert nodes says what it does or why it is dimmed", () => {
  assert.equal(insertNodesNote(true, 3), "Divides into 3 parts.");
  assert.match(insertNodesNote(false, 3), /Select a segment/);
});

test("Delete, keep shape tells the deviation in the display unit, refusals and kept paths", () => {
  assert.equal(keepShapeNoticeText("deviation:0.3100", "mm"), "Shape changed by up to 0.31 mm.");
  assert.equal(keepShapeNoticeText("deviation:2.5400", "in"), "Shape changed by up to 0.100 in.");
  assert.equal(keepShapeNoticeText("deviation:1.0000", "cm"), "Shape changed by up to 0.10 cm.");
  assert.equal(keepShapeNoticeText("refused:open", "mm"), "Not deleted: a path keeps at least 2 nodes.");
  assert.equal(keepShapeNoticeText("refused:closed", "mm"), "Not deleted: a closed path keeps at least 3 nodes.");
  assert.equal(keepShapeNoticeText("kept:1", "mm"), "1 path kept its nodes.");
  assert.equal(keepShapeNoticeText("kept:2", "mm"), "2 paths kept their nodes.");
  assert.equal(keepShapeNoticeText("deviation:0.3100;kept:1", "mm"), "Shape changed by up to 0.31 mm. 1 path kept its nodes.");
  assert.equal(keepShapeNoticeText("", "mm"), null);
});

test("Clean up has no success notice, only an empty result and what it skipped", () => {
  assert.equal(cleanUpNoticeText("changed;locked:0;hidden:0"), null);
  assert.equal(cleanUpNoticeText("nothing;locked:0;hidden:0"), CLEAN_UP_NOTHING);
  assert.equal(cleanUpNoticeText("changed;locked:1;hidden:2"), "Skipped: 1 locked path, 2 hidden paths.");
  assert.equal(
    cleanUpNoticeText("nothing;locked:1;hidden:0"),
    "Nothing to clean up. Skipped: 1 locked path.",
  );
  assert.equal(cleanUpNoticeText("refused;locked:0;hidden:0"), null);
});

test("the key of Delete, keep shape follows the platform", () => {
  assert.equal(keepShapeKeyName(false), "Ctrl+Delete");
  assert.equal(keepShapeKeyName(true), "Cmd+Backspace");
});
