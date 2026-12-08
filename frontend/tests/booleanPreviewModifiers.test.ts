// Run with `npm test`. The modifier rule of the Boolean buttons
// (`specs/0016-boolean-operations/specification.md`, addendum "Preview").

import assert from "node:assert/strict";
import { test } from "node:test";

import { clickMode, previewModifierNote } from "../src/lib/booleanText.ts";

const keys = (shiftKey: boolean, ctrlKey: boolean, metaKey = false) => ({
  shiftKey,
  ctrlKey,
  metaKey,
});

test("a plain click, and Ctrl alone, apply", () => {
  assert.deepEqual(clickMode(keys(false, false)), { kind: "apply" });
  assert.deepEqual(clickMode(keys(false, true)), { kind: "apply" });
});

test("Shift previews, Ctrl+Shift (or Cmd+Shift) previews the reversed stacking order", () => {
  assert.deepEqual(clickMode(keys(true, false)), { kind: "preview", reverse: false });
  assert.deepEqual(clickMode(keys(true, true)), { kind: "preview", reverse: true });
  assert.deepEqual(clickMode(keys(true, false, true)), { kind: "preview", reverse: true });
});

test("the tooltip names both modifiers", () => {
  const note = previewModifierNote();
  assert.match(note, /Shift\+click/);
  assert.match(note, /Ctrl\+Shift\+click/);
});
