// `specs/0151-generator-ui-polish` slice 4 item 1 (criteria 2 and 6): the hint line, the tooltips
// and the keyboard rules of the Generators bar. The keyboard-only pass runs on the bar's model
// (the same functions the bar draws with): Tab lands on one stop, the arrows move the focus without
// arming, Space or Enter presses the focused segment, Escape releases it.

import assert from "node:assert/strict";
import { test } from "node:test";

import type { GeneratorKindEntry } from "../src/lib/generatedView.ts";
import { escapeAction, focusTarget, hintLine, nounOf, segmentTooltip, tabStopOf } from "../src/lib/generatorsBarWords.ts";

const entry = (id: string, label: string, extra: Partial<GeneratorKindEntry> = {}): GeneratorKindEntry => ({
  id,
  label,
  segment: label,
  source: false,
  icon: "Box",
  ...extra,
});
const KINDS = [
  entry("curvyo.generators/box", "Box"),
  entry("curvyo.generators/gear", "Gear"),
  entry("curvyo.generators/rounded-box", "Rounded box"),
  entry("curvyo.generators/path-box", "Path box", { segment: "Box from path", source: true }),
  entry("curvyo.codes/qr", "QR code", { segment: "Code", family: "code" }),
];

test("the hint line names what the next click does, and is empty while nothing is armed", () => {
  assert.equal(hintLine(KINDS, ""), "");
  assert.equal(hintLine(KINDS, "curvyo.generators/box"), "Click the canvas to place a box.");
  assert.equal(hintLine(KINDS, "curvyo.generators/rounded-box"), "Click the canvas to place a rounded box.");
  assert.equal(hintLine(KINDS, "curvyo.codes/qr"), "Click the canvas to place a QR code.");
  assert.equal(hintLine(KINDS, "curvyo.generators/path-box"), "Click an outline to build a path box from it.");
  assert.equal(hintLine(KINDS, "curvyo.future/unknown"), "");
});

test("nouns keep names and acronyms, lower-case plain words", () => {
  assert.equal(nounOf("Box"), "box");
  assert.equal(nounOf("EAN-13"), "EAN-13");
  assert.equal(nounOf("Data Matrix"), "Data Matrix");
  assert.equal(hintLine([entry("a/b", "EAN-13")], "a/b"), "Click the canvas to place an EAN-13.");
});

test("every segment has a tooltip with its name and what it makes", () => {
  assert.equal(segmentTooltip(KINDS[0]!), "Box: a laser box with finger joints");
  assert.equal(segmentTooltip(KINDS[3]!), "Box from path: a box built on a closed outline you pick");
  assert.equal(segmentTooltip(KINDS[4]!), "Code: a QR code, barcode or Data Matrix");
  assert.equal(segmentTooltip(entry("x/y", "Spring")), "Spring");
  assert.equal(segmentTooltip(entry("x/y", "Spring", { loading: true })), "Spring (Loading font…)");
  for (const kind of KINDS) {
    assert.ok(segmentTooltip(kind).startsWith(`${kind.segment}:`), kind.id);
  }
});

test("keyboard only: one Tab stop, arrows move without arming, Escape releases", () => {
  // Tab lands on the first segment, or on the pressed one.
  assert.equal(tabStopOf(KINDS, ""), 0);
  assert.equal(tabStopOf(KINDS, "curvyo.generators/gear"), 1);
  // Arrows wrap, Home and End jump, other keys are not the bar's.
  assert.equal(focusTarget("ArrowRight", 4, 5), 0);
  assert.equal(focusTarget("ArrowLeft", 0, 5), 4);
  assert.equal(focusTarget("Home", 3, 5), 0);
  assert.equal(focusTarget("End", 0, 5), 4);
  assert.equal(focusTarget("Enter", 0, 5), null);
  assert.equal(focusTarget(" ", 0, 5), null);
  // Escape: release first, then the keyboard goes back to the canvas for the second one.
  assert.equal(escapeAction("curvyo.generators/gear"), "release");
  assert.equal(escapeAction(""), "canvas");
});
