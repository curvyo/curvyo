// `specs/yccg-cloud` c1 UX pass 1, finding 17: the workspace list's keys (ux-notes 18.3, 18.8).
import assert from "node:assert/strict";
import { test } from "node:test";

import { PAGE_ROWS, TYPE_RESET_MS, moveTarget, tabStop, typeAheadTarget, typedWord } from "../src/lib/listKeys.ts";

test("Up, Down, Home, End and the Page keys move and stop at the ends", () => {
  assert.equal(moveTarget("ArrowDown", 0, 3), 1);
  assert.equal(moveTarget("ArrowDown", 2, 3), 2);
  assert.equal(moveTarget("ArrowUp", 0, 3), 0);
  assert.equal(moveTarget("Home", 2, 3), 0);
  assert.equal(moveTarget("End", 0, 3), 2);
  assert.equal(moveTarget("PageDown", 0, 20), PAGE_ROWS);
  assert.equal(moveTarget("PageUp", 3, 20), 0);
  assert.equal(moveTarget("x", 0, 3), null);
  assert.equal(moveTarget("Home", 0, 0), null);
});

test("type-ahead jumps to the next row starting with the letters", () => {
  const labels = ["Box job", "Lid kit", "lid 2", "Vase"];
  assert.equal(typeAheadTarget(labels, 0, "v"), 3);
  assert.equal(typeAheadTarget(labels, 0, "l"), 1);
  assert.equal(typeAheadTarget(labels, 1, "l"), 2, "the same letter again steps on");
  assert.equal(typeAheadTarget(labels, 2, "ll"), 1, "a repeated letter is the same letter");
  assert.equal(typeAheadTarget(labels, 0, "lid 2"), 2);
  assert.equal(typeAheadTarget(labels, 0, "z"), -1);
});

test("the typed word grows while keys come quickly and is none for other keys", () => {
  assert.equal(typedWord("", "l", 0, false), "l");
  assert.equal(typedWord("l", "i", 100, false), "li");
  assert.equal(typedWord("li", "d", TYPE_RESET_MS + 1, false), "d");
  assert.equal(typedWord("", "Enter", 0, false), null);
  assert.equal(typedWord("", " ", 0, false), null);
  assert.equal(typedWord("", "a", 0, true), null);
});

test("the one Tab stop is the focused row, else the open one, else the first", () => {
  const ids = ["a", "b", "c"];
  assert.equal(tabStop(ids, "c", "b"), 2);
  assert.equal(tabStop(ids, null, "b"), 1);
  assert.equal(tabStop(ids, "gone", null), 0);
});
