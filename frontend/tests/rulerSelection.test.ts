// Run with `npm test`. Where the selection's extent falls on a ruler strip
// (`src/lib/rulerSelection.ts`, `specs/0015` criteria 40 to 45).

import assert from "node:assert/strict";
import { test } from "node:test";

import { selectionSpan } from "../src/lib/rulerSelection.ts";

// x 10..30 mm, y 20..60 mm.
const EXTENT = [10, 20, 30, 60];

test("no selection has no span", () => {
  assert.equal(selectionSpan([], true, 0, 2, 800), null);
});

test("the horizontal strip takes x and the vertical strip y, from mm to px", () => {
  assert.deepEqual(selectionSpan(EXTENT, true, 0, 2, 800), { start: 20, end: 60, startEdge: true, endEdge: true });
  assert.deepEqual(selectionSpan(EXTENT, false, 0, 2, 800), { start: 40, end: 120, startEdge: true, endEdge: true });
});

test("pan and zoom move the span: the view origin is subtracted before scaling", () => {
  assert.deepEqual(selectionSpan(EXTENT, true, 5, 4, 800), { start: 20, end: 100, startEdge: true, endEdge: true });
});

test("a span running past the strip is clamped and loses that edge tick", () => {
  assert.deepEqual(selectionSpan(EXTENT, true, 20, 10, 150), { start: 0, end: 100, startEdge: false, endEdge: true });
  assert.deepEqual(selectionSpan(EXTENT, true, 0, 10, 200), { start: 100, end: 200, startEdge: true, endEdge: false });
  assert.deepEqual(selectionSpan(EXTENT, true, 15, 1, 5), { start: 0, end: 5, startEdge: false, endEdge: false });
});

test("an extent wholly off the strip has no span", () => {
  assert.equal(selectionSpan(EXTENT, true, 100, 2, 800), null);
  assert.equal(selectionSpan(EXTENT, true, 0, 2, 10), null);
});

test("a zero-width extent is a span of zero length that keeps both ticks", () => {
  assert.deepEqual(selectionSpan([5, 5, 5, 5], true, 0, 2, 800), { start: 10, end: 10, startEdge: true, endEdge: true });
});
