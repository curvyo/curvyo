// Run with `npm test`. The Simplify sentences and gates of `src/lib/nodeEditText.ts`
// (`specs/0172-node-edit-overhaul` criteria 34, 35, 43).

import assert from "node:assert/strict";
import { test } from "node:test";

import { centreFieldStep, centreFieldText } from "../src/lib/centreLinesText.ts";
import {
  SIMPLIFY_FIELD,
  clampTolerance,
  deviationReadout,
  nodesReadout,
  SIMPLIFY_BUTTON_NAME,
  simplifyChordAllowed,
  simplifyNoticeText,
  simplifyTooltipNote,
  unchangedReadout,
  unchangedReasonReadouts,
} from "../src/lib/nodeEditText.ts";

const chord = { key: "l", ctrlKey: true, metaKey: false, shiftKey: false, altKey: false, repeat: false };
const idle = { tool: "node", typing: false, dragging: false, chipOpen: false };

test("a typed tolerance is clamped to 0.001 to 10 mm and says when it was limited", () => {
  assert.deepEqual(clampTolerance("0.1"), { value: 0.1, limited: false });
  assert.deepEqual(clampTolerance("0,25 mm"), { value: 0.25, limited: false });
  assert.deepEqual(clampTolerance("0"), { value: 0.001, limited: true });
  assert.deepEqual(clampTolerance("99"), { value: 10, limited: true });
  assert.equal(clampTolerance("abc"), null);
  assert.equal(clampTolerance(""), null);
});

test("the readout words", () => {
  assert.equal(nodesReadout(240, 38), "Nodes 240 to 38");
  assert.equal(deviationReadout(0.07), "Max deviation 0.070 mm");
  assert.equal(unchangedReadout(0), null);
  assert.equal(unchangedReadout(2), "2 unchanged");
});

test("a clean Apply has no notice; skipped and unchanged items are named", () => {
  const none = { unchanged: 0, locked: 0, hidden: 0, notPaths: 0 };
  assert.equal(simplifyNoticeText(none), null);
  assert.equal(simplifyNoticeText({ ...none, unchanged: 2, locked: 1 }), "2 unchanged, 1 locked skipped");
  assert.equal(simplifyNoticeText({ ...none, notPaths: 1 }), "1 not a path skipped");
});

test("Ctrl+L opens Simplify once per press in the Node and Select tool only", () => {
  assert.equal(simplifyChordAllowed(chord, idle), true);
  assert.equal(simplifyChordAllowed({ ...chord, ctrlKey: false, metaKey: true }, { ...idle, tool: "select" }), true);
  assert.equal(simplifyChordAllowed({ ...chord, repeat: true }, idle), false);
  assert.equal(simplifyChordAllowed({ ...chord, shiftKey: true }, idle), false);
  assert.equal(simplifyChordAllowed(chord, { ...idle, tool: "pen" }), false);
  assert.equal(simplifyChordAllowed(chord, { ...idle, typing: true }), false);
  assert.equal(simplifyChordAllowed(chord, { ...idle, dragging: true }), false);
  assert.equal(simplifyChordAllowed(chord, { ...idle, chipOpen: true }), false);
  assert.equal(simplifyChordAllowed({ ...chord, key: "k" }, idle), false);
});

test("the tooltip names the shortcut, or the reason when dimmed", () => {
  assert.equal(simplifyTooltipNote(true), "Fewer nodes within a tolerance.");
  assert.equal(SIMPLIFY_BUTTON_NAME, "Simplify… (Ctrl+L)");
  assert.equal(simplifyTooltipNote(false), "Select a path.");
});

test("the Tolerance field shows all three decimals of a stepped value", () => {
  assert.equal(centreFieldText(SIMPLIFY_FIELD, 0.101), "0.101");
  assert.equal(centreFieldText(SIMPLIFY_FIELD, 0.1), "0.100");
  assert.equal(centreFieldText(SIMPLIFY_FIELD, 10), "10.000");
});

test("the Tolerance field steps 0.01 mm, Shift 0.1, Ctrl 0.001 (ux-notes 6.2)", () => {
  assert.equal(centreFieldStep(SIMPLIFY_FIELD, 0.1, 1, "normal"), 0.11);
  assert.equal(centreFieldStep(SIMPLIFY_FIELD, 0.1, 1, "coarse"), 0.2);
  assert.equal(centreFieldStep(SIMPLIFY_FIELD, 0.1, 1, "fine"), 0.101);
});

// Criterion 99: the bar lengths in the display unit (the number logic is Rust's, tested in
// `curvyo-ui-core/src/bar_length.rs`; here the words that carry the unit).
import { MILLIMETRES, nameInUnit, unitWord } from "../src/lib/barLength.ts";

test("the bar length names the display unit and keeps millimetres unchanged", () => {
  assert.equal(unitWord("in"), "inches");
  assert.equal(unitWord("cm"), "centimetres");
  assert.equal(nameInUnit("Tolerance, millimetres", "in"), "Tolerance, inches");
  assert.equal(nameInUnit(SIMPLIFY_FIELD.name, "mm"), "Tolerance, millimetres");
  assert.equal(MILLIMETRES.text(0.1), "0.1");
  assert.deepEqual(MILLIMETRES.parse("0", 0.001, 10), { mm: 0.001, limited: true });
  assert.equal(MILLIMETRES.parse("abc", 0.001, 10), null);
});

test("the readouts take the display unit's text", () => {
  const inches = { symbol: "in", text: (mm: number) => (mm / 25.4).toFixed(4), parse: () => null };
  assert.equal(deviationReadout(0.1, inches), "Max deviation 0.0039 in");
  assert.equal(deviationReadout(0.07), "Max deviation 0.070 mm");
});

test("a kept path says why (criterion 95)", () => {
  const some = { unchanged: 3, area: 2, crossing: 1, nothingChanged: false };
  assert.deepEqual(unchangedReasonReadouts(some), ["2 unchanged: the area would change", "1 unchanged: it would cross itself"]);
  assert.deepEqual(unchangedReasonReadouts({ unchanged: 1, area: 1, crossing: 0, nothingChanged: true }), ["Unchanged: the area would change"]);
  assert.deepEqual(unchangedReasonReadouts({ unchanged: 2, area: 0, crossing: 0, nothingChanged: false }), ["2 unchanged"]);
  assert.deepEqual(unchangedReasonReadouts({ unchanged: 0, area: 0, crossing: 0, nothingChanged: false }), []);
});
