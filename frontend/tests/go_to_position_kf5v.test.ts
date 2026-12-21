// `specs/kf5v-go-to-position`: the Go to position row of the Jog tab as far as the shell decides
// it: the session's view, the shown text, the words of the footer while it moves, what the fields
// keep and the wiring of the row. The rules (legs, travel, refusals) are Rust's and tested there.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
  type PositionLeg,
  currentLeg,
  decodeGoView,
  goingLine,
  keepTyped,
  keptTyped,
  shownText,
} from "../src/lib/goToPosition.ts";
import { goFailure, isPositionFailure } from "../src/lib/machinePointsView.ts";

const source = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");

const UP_THEN_ACROSS: PositionLeg[] = [
  { z: -15, feed: 1000 },
  { x: -50, y: -20, feed: 1000 },
];
const ACROSS_THEN_DOWN: PositionLeg[] = [
  { x: -50, y: -20, feed: 1000 },
  { z: -23, feed: 1000 },
];

test("c01 a view of an unavailable row decodes to no row", () => {
  assert.equal(decodeGoView('{"available":false}').available, false);
  assert.equal(decodeGoView("null").available, false);
  assert.equal(decodeGoView("{").available, false);
  const view = decodeGoView('{"available":true,"z":false,"errors":[null,null,null],"legs":null,"phases":[],"cause":"Nothing typed","outside":null}');
  assert.equal(view.available, true);
  assert.equal(view.cause, "Nothing typed");
});

test("c03 a committed text shows with three decimals and the minus as U+2212, an empty one stays empty", () => {
  assert.equal(shownText("-3"), "−3.000");
  assert.equal(shownText("−3"), "−3.000");
  assert.equal(shownText("12.5"), "12.500");
  assert.equal(shownText(""), "");
  assert.equal(shownText("abc"), "abc");
});

test("c04 the footer says Z up while the rising leg runs and Z down while the last leg sinks", () => {
  const phases = ["up", "across"];
  assert.equal(goingLine(phases, UP_THEN_ACROSS, [-90, -30, -22]), "Going to position · Z up");
  assert.equal(goingLine(phases, UP_THEN_ACROSS, [-90, -30, -15]), "Going to position");
  const down = ["across", "down"];
  assert.equal(goingLine(down, ACROSS_THEN_DOWN, [-90, -30, -22]), "Going to position");
  assert.equal(goingLine(down, ACROSS_THEN_DOWN, [-50, -20, -22]), "Going to position · Z down");
  assert.equal(currentLeg(ACROSS_THEN_DOWN, null), 0);
  assert.equal(currentLeg(ACROSS_THEN_DOWN, [-50, -20, -23]), 1);
});

test("c12 the fields keep their texts per machine for the session", () => {
  assert.deepEqual(keptTyped("never-typed"), ["", "", ""]);
  keepTyped("mill", ["50", "", "-3"]);
  assert.deepEqual(keptTyped("mill"), ["50", "", "-3"]);
  assert.deepEqual(keptTyped("laser"), ["", "", ""]);
});

test("c12 a failure of Go to position shows in the Move section, with the connector's words", () => {
  const text = goFailure("position", "Outside the travel");
  assert.equal(text, "Go to position stopped: Outside the travel.");
  assert.equal(isPositionFailure(text), true);
  assert.equal(isPositionFailure(goFailure("Work zero 2", "Home first")), false);
  assert.equal(isPositionFailure(null), false);
});

test("c01 c02 the row draws X and Y, Z only where the session says so, and Enter presses Go to", () => {
  const row = source("components/machinePane/GoToRow.tsx");
  assert.match(row, /view\.z \? AXES : AXES\.slice\(0, 2\)/);
  assert.match(row, /onEnter=\{go\.press\}/);
  assert.match(row, /`\$\{axis\} work position, millimetres`/);
  assert.match(row, /aria-label=\{GO_NAME\}/);
  // Empty by default: no placeholder, no prefilled value.
  assert.doesNotMatch(row, /placeholder=/);
});

test("c01 under 440 px Go to shows its glyph only, and the row is in the Jog tab", () => {
  const row = source("components/machinePane/GoToRow.tsx");
  assert.match(row, /iconOnly=\{narrow\}/);
  const tab = source("components/machinePane/JogTab.tsx");
  assert.match(tab, /<GoToRow go=\{go\}/);
  assert.match(tab, /narrow=\{narrow\}/);
});

test("c05 no new host command: the legs go out with the hold command of Go to point", () => {
  const hook = source("hooks/useMachinePoints.ts");
  assert.equal((hook.match(/connector_path_hold/g) ?? []).length, 1);
  assert.doesNotMatch(source("hooks/useGoToPosition.ts"), /invoke\(/);
});
