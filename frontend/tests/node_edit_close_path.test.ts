// Run with `npm test`. `closePathShown` of `src/lib/penText.ts` against criteria 16 and 17 of
// `specs/0172-node-edit-overhaul/specification.md`: the Close path group is in the Node bar only
// when the editing set holds an open path or open outline.

import assert from "node:assert/strict";
import { test } from "node:test";

import { closeDimmed, closePathShown, type ClosePathState } from "../src/lib/penText.ts";

const state = (patch: Partial<ClosePathState>): ClosePathState => ({
  closable: 0,
  skipped: 0,
  ...patch,
});

test("a closed rectangle, an ellipse primitive or a closed compound give all-zero counts: no group", () => {
  assert.equal(closePathShown(state({})), false);
  assert.equal(closePathShown(state({ closableOutlines: 0, skippedOutlines: 0 })), false);
});

test("an open path of 2 nodes shows the group, dimmed", () => {
  const open2 = state({ skipped: 1 });
  assert.equal(closePathShown(open2), true);
  assert.equal(closeDimmed(open2), true);
});

test("an open path of 3 nodes shows the group, enabled", () => {
  const open3 = state({ closable: 1 });
  assert.equal(closePathShown(open3), true);
  assert.equal(closeDimmed(open3), false);
});

test("a closed path with an open one of 5 nodes shows the group, enabled", () => {
  const mix = state({ closable: 1 });
  assert.equal(closePathShown(mix), true);
  assert.equal(closeDimmed(mix), false);
});

test("an open outline of a compound path counts like an open path", () => {
  assert.equal(closePathShown(state({ closableOutlines: 1 })), true);
  assert.equal(closePathShown(state({ skippedOutlines: 1 })), true);
});
