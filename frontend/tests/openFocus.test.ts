// `specs/yccg-cloud` c1 UX pass 3, N8: after a mouse press on a cloud row the Workspace section
// that appears later does not take the focus from the canvas; a key press lets it.
import assert from "node:assert/strict";
import { test } from "node:test";

import { CANVAS_WISH_MS, clearCanvasWish, treeMayTakeFocus, wantCanvasAfterOpen } from "../src/lib/openFocus.ts";

test("a mouse press keeps the tree from taking the focus for a while", () => {
  wantCanvasAfterOpen(1000);
  assert.equal(treeMayTakeFocus(1000 + 700), false, "the section appeared 0.7 s later");
  assert.equal(treeMayTakeFocus(1000 + CANVAS_WISH_MS), true);
});

test("a key press lets the tree take the focus", () => {
  wantCanvasAfterOpen(5000);
  clearCanvasWish();
  assert.equal(treeMayTakeFocus(5001), true);
});
