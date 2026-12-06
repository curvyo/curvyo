// Run with `npm test`. The X and Y field texts of the Node bar
// (`specs/0172-node-edit-overhaul` criteria 81, 82, 84, ux-notes 18, 23.3).

import assert from "node:assert/strict";
import { test } from "node:test";

import { NODE_KEYS_TOOLTIP } from "../src/lib/nudgeText.ts";
import {
  NODE_CANVAS_DESCRIPTION,
  POSITION_DIMMED_NOTE,
  positionCentreNote,
  positionDescription,
  positionFieldName,
  positionRefusalText,
} from "../src/lib/nodeEditText.ts";

test("the fields are named by the display unit and describe several nodes", () => {
  assert.equal(positionFieldName("x", "millimetres"), "Node X, millimetres");
  assert.equal(positionFieldName("y", "inches"), "Node Y, inches");
  assert.equal(positionDescription(3), "Centre of 3 selected nodes");
  assert.equal(positionDescription(1), undefined);
  assert.equal(positionCentreNote(3), "Centre of 3 nodes.");
  assert.equal(positionCentreNote(1), null);
});

test("a refused text says why and a taken one says nothing", () => {
  assert.equal(positionRefusalText("invalid:number"), "Enter a number");
  assert.equal(positionRefusalText("invalid:far"), "Too far from the document.");
  assert.equal(positionRefusalText("committed"), null);
  assert.equal(positionRefusalText("unchanged"), null);
  assert.equal(POSITION_DIMMED_NOTE, "Select a node.");
});

test("the canvas and the rail tell the keys of the node walk", () => {
  assert.equal(NODE_CANVAS_DESCRIPTION, "Tab moves between nodes. Enter edits the position.");
  assert.equal(NODE_KEYS_TOOLTIP, "Arrows nudge 1 mm, Shift 10 mm. Tab selects the next node. Ctrl+A selects all. Alt+drag: lasso.");
});
