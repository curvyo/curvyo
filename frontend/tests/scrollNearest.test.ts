// `specs/yccg-cloud` c1 UX pass 2, N3: the preselected workspace is scrolled into its list.
import assert from "node:assert/strict";
import { test } from "node:test";

import { scrollTopToShow } from "../src/lib/scrollNearest.ts";

test("an item below the view scrolls up to its bottom edge", () => {
  assert.equal(scrollTopToShow(0, 160, 1447, 32), 1479 - 160);
});

test("an item above the view scrolls to its top, one in view does not move the list", () => {
  assert.equal(scrollTopToShow(500, 160, 100, 32), 100);
  assert.equal(scrollTopToShow(100, 160, 120, 32), 100);
});

test("an item taller than the view shows its top", () => {
  assert.equal(scrollTopToShow(0, 20, 60, 32), 60);
});
