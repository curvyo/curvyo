// Run with `npm test`. The sentences of `src/lib/nodeEditText.ts` against section 11 of the UX notes
// of `specs/0172-node-edit-overhaul`.

import assert from "node:assert/strict";
import { test } from "node:test";

import { reverseTooltipNote, skippedNoticeText } from "../src/lib/nodeEditText.ts";

test("a clean command has no notice", () => {
  assert.equal(skippedNoticeText({ locked: 0, hidden: 0, notPaths: 0 }), null);
});

test("skipped parts are counted, singular and plural, zero parts left out", () => {
  assert.equal(skippedNoticeText({ locked: 1, hidden: 0, notPaths: 0 }), "Skipped: 1 locked path.");
  assert.equal(
    skippedNoticeText({ locked: 2, hidden: 1, notPaths: 3 }),
    "Skipped: 2 locked paths, 1 hidden path, 3 shapes (not paths).",
  );
});

test("the Reverse tooltip names the reason when dimmed", () => {
  assert.equal(reverseTooltipNote(true), "Start and end swap; the shape stays.");
  assert.equal(reverseTooltipNote(false), "Select a path.");
});
