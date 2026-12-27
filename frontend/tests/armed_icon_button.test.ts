// The armed trash of a list row is filled red with a white glyph: the look carries both colours
// and none of the resting ones, so no utility out-ranks another in the generated stylesheet.
import assert from "node:assert/strict";
import { test } from "node:test";

import { iconButtonClass } from "../src/components/ui/looks.ts";

test("armed icon button has the destructive fill and no transparent or resting colour", () => {
  const armed = iconButtonClass("armed", 24);
  assert.match(armed, /(^| )bg-\[var\(--destructive\)\]/);
  assert.match(armed, /(^| )text-white/);
  assert.doesNotMatch(armed, /bg-transparent/);
  assert.doesNotMatch(armed, /text-\[var\(--toolbar-icon\)\]/);
  assert.doesNotMatch(armed, /editor-accent-hover/);
});

test("plain icon button keeps the transparent fill and the toolbar glyph colour", () => {
  const plain = iconButtonClass("plain", 24);
  assert.match(plain, /bg-transparent/);
  assert.match(plain, /text-\[var\(--toolbar-icon\)\]/);
});
