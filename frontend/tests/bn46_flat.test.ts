/** `specs/bn46-cnc-flat-and-round-operations`: the kind words, the bars of the new fields and the
 * mill kinds' own row 2 key (criteria 1, 47, `ux-notes.md` 1.1, 3.3). */
import assert from "node:assert/strict";
import { test } from "node:test";

import { kindButtonName } from "../src/lib/kindButtons.ts";
import { familyTrack } from "../src/lib/settingsTrack.ts";
import { MILL_KINDS_ROW2_KEY, readMillKindsOpen, writeMillKindsOpen } from "../src/lib/textBarRows.ts";

test("the four kinds have their UI words, Dogbone slot in sentence case", () => {
  assert.deepEqual(
    (["face", "bore", "chamfer", "dogbone"] as const).map((k) => kindButtonName(k)),
    ["Face", "Bore", "Chamfer", "Dogbone slot"],
  );
});

test("Ramp angle ends at 20 degrees, Angle at 179 and a Chamfer's Width at its bit's limit", () => {
  assert.equal(familyTrack("ramp_angle_deg", {}, "face").max, 20);
  assert.equal(familyTrack("angle_deg", {}, "face").max, 179);
  assert.equal(familyTrack("width_mm", { widthMax: 1.2 }, "chamfer").max, 1.2);
  assert.equal(familyTrack("depth_mm", { maxDepth: 60 }, "bore").max, 60);
});

test("the mill kinds' row 2 is its own key, closed until opened", () => {
  const store = new Map<string, string>();
  const storage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) };
  assert.equal(MILL_KINDS_ROW2_KEY, "curvyo.mill-kinds-row2");
  assert.equal(readMillKindsOpen(storage), false);
  writeMillKindsOpen(true, storage);
  assert.equal(readMillKindsOpen(storage), true);
  assert.equal(store.get("curvyo.stitch-kinds-row2"), undefined);
});
