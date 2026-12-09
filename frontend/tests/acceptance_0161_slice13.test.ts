// `specs/0161-cnc-output` slices 13 and 14 (criteria 137, 138, 147; UX 28.1, 29.1): the bars of
// a Pocket's Engagement, Spacing and Leave, and the signed Offset bar that grows from its zero
// mark (N60).

import assert from "node:assert/strict";
import { test } from "node:test";

import { familyTrack, trackBar, trackZero } from "../src/lib/settingsTrack.ts";

test("137, 138: Engagement, Spacing and Leave bars span their ranges", () => {
  const engagement = familyTrack("engagement_percent", {}, "pocket");
  assert.deepEqual([engagement.min, engagement.max], [5, 50]);
  const spacing = familyTrack("spacing_percent", {}, "pocket");
  assert.deepEqual([spacing.min, spacing.max], [50, 100]);
  const leave = familyTrack("leave_mm", {}, "pocket");
  assert.deepEqual([leave.min, leave.max], [0, 1]);
});

test("147, N60: the Offset bar is signed with its zero mark in the middle", () => {
  const offset = familyTrack("offset_mm", {}, "pocket");
  assert.deepEqual([offset.min, offset.max], [-50, 50]);
  assert.equal(trackZero(offset), 0.5);
  assert.equal(trackBar(offset, -25), 0.25);
  assert.equal(trackZero(familyTrack("leave_mm", {}, "pocket")), null);
  // A negative minimum alone draws no zero mark (the embroidery's Expand keeps its bar).
  assert.equal(trackZero(familyTrack("expand_mm", {}, "fill")), null);
});
