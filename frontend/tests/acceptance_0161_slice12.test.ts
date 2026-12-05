// `specs/0161-cnc-output` slice 12 (criterion 133): a V-carve's Max depth bar ends at the limit
// the session sends (the bit's cutting length, or the Z travel with Go deeper than the bit).

import assert from "node:assert/strict";
import { test } from "node:test";

import { familyTrack } from "../src/lib/settingsTrack.ts";

test("133: the Max depth bar ends at the sent limit", () => {
  assert.equal(familyTrack("max_depth_mm", { maxDepth: 12.7 }, "vcarve").max, 12.7);
  assert.equal(familyTrack("max_depth_mm", { maxDepth: 60 }, "vcarve").max, 60);
  assert.equal(familyTrack("max_depth_mm", { maxDepth: 4 }, "vcarve").max, 4);
});
