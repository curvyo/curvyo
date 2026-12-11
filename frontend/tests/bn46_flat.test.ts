/** `specs/bn46-cnc-flat-and-round-operations`: the kind words, the bars of the new fields and the
 * mill kinds' own row 2 key (criteria 1, 47, `ux-notes.md` 1.1, 3.3). */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { kindButtonName } from "../src/lib/kindButtons.ts";
import { familyTrack, trackShown, trackText } from "../src/lib/settingsTrack.ts";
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

const panel = (path: string) => readFileSync(new URL(`../src/components/panel/${path}`, import.meta.url), "utf8");

test("a Chamfer's Width is described by its depth line and shows the bit's limit to the hundredth", () => {
  assert.match(panel("FlatBody.tsx"), /key: "width_mm"[^\n]*describedBy: "chamfer-depth-line"/);
  assert.match(panel("FamilyBody.tsx"), /describedBy=\{f\.describedBy\}/);
  assert.equal(trackText(familyTrack("width_mm", { widthMax: 6.35 }, "chamfer"), 6.35), "6.35");
});

test("a Pocket's Offset shows a true minus on the field and sends the hyphen", () => {
  const offset = familyTrack("offset_mm", {}, "pocket");
  assert.equal(trackShown(offset, -2), "\u22122");
  assert.equal(trackText(offset, -2), "-2");
  assert.equal(trackShown(familyTrack("depth_mm", {}, "pocket"), 3), "3");
});

test("the Pocket's Pattern strip takes its own full line under Spacing", () => {
  assert.match(panel("FamilyBody.tsx"), /label="Pattern" cells=\{PATTERNS\}[^\n]*width="w-\[228px\]"/);
});
