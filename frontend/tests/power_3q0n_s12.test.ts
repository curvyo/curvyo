// `specs/3q0n-machine-setup-and-jog` slice 12: the Power step as far as the shell decides it: the
// decoders of the session's view and actions, the footer words, the chart's geometry, and the
// wiring a source check can see (the fire press goes through the one host command, nothing pops
// open, no success notice, the Use press is the correction step's own). The rules (the gates, the
// order, the linearity, the proposal) are Rust's and tested there.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { curveGeometry, curveName, decodePower, decodePowerActions, POWER_TITLE, powerFooter, type PowerStepRow } from "../src/lib/powerView.ts";
import { stepFooter } from "../src/lib/machineSetupView.ts";
import { rampStartRefusal } from "../src/lib/connectorText.ts";
import { barName } from "../src/lib/testGridBar.ts";
import { decodeTestGridView } from "../src/lib/testGridView.ts";

const source = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");

const steps = (watts: (number | null)[]): PowerStepRow[] =>
  watts.map((w, i) => ({ n: i + 1, percent: (i + 1) * 10, s: (i + 1) * 100, reading: w === null ? "" : String(w), error: null, fired: false, current: i === 0, watts: w }));

const view = (extra: Record<string, unknown> = {}) =>
  JSON.stringify({
    available: true,
    supported: true,
    checks: [],
    duration: { text: "2.0", error: null },
    steps: steps([4, null, null, null, 20, null, null, null, null, 40]),
    fire: { enabled: false, cause: "Not everything confirmed", label: "Fire 10 % for 2.0 s" },
    firing: false,
    unconfirmed: false,
    words: null,
    started: false,
    linearity: { percent: 1.9, at: 50, text: "Linearity error 1.9 % (at 50 %)" },
    result: { kind: "empty", measured_line: null, row: null, differ_line: null, announce: null },
    ramp: {
      line: "No ramp placed yet.",
      squares: [],
      place: { enabled: true, cause: null },
      floor: null,
      saturation: null,
      picks: null,
    },
    floor: null,
    saturation: null,
    summary: "Not tested",
    ...extra,
  });

test("S12-C5: Power is a step titled Power and the footer counts it", () => {
  assert.equal(POWER_TITLE, "Power");
  assert.equal(stepFooter(6, 8), "Step 7 of 8");
});

test("S12-C6: the footer names the step that fires and the unconfirmed laser", () => {
  const base = "Step 7 of 8";
  assert.equal(powerFooter(base, null), base);
  const idle = decodePower(view());
  assert.equal(powerFooter(base, idle), base);
  assert.equal(powerFooter(base, decodePower(view({ firing: true }))), `${base} · Firing step 1`);
  assert.equal(powerFooter(base, decodePower(view({ unconfirmed: true }))), `${base} · Laser state not confirmed`);
});

test("S12-C12: a member's view is none and the actions decode as the session says", () => {
  assert.equal(decodePower(JSON.stringify({ available: false })), null);
  assert.equal(decodePower("nonsense"), null);
  assert.deepEqual(decodePowerActions('{"actions":[{"do":"fire","s":100,"dwell_ms":2000,"step":0}]}'), [{ do: "fire", s: 100, dwell_ms: 2000, step: 0 }]);
  assert.deepEqual(decodePowerActions("{}"), []);
  assert.deepEqual(decodePowerActions(undefined), []);
});

test("S12-C9: the chart breaks at a gap, draws the straight line through the ends and rings the worst step", () => {
  const rows = steps([4, null, 12, 16, 20, null, null, null, null, 40]);
  const g = curveGeometry(rows, 50, 320, 160, 12);
  assert.equal(g.segments.length, 3, "a gap breaks the line");
  assert.deepEqual(g.segments.map((s) => s.length), [1, 3, 1]);
  assert.ok(g.line !== null);
  assert.equal(g.top, 40);
  assert.equal(g.segments.flat().filter((p) => p.ringed).length, 1);
  const one = curveGeometry(steps([null, null, null, null, null, null, null, null, null, 40]), null, 320, 160, 12);
  assert.equal(one.line, null, "fewer than two readings: no line");
  assert.equal(curveGeometry(steps([1, null, null, null, null, null, null, null, null, 2]), null, 320, 160, 12).top, 5, "at least 5 W");
});

test("S12-C9: the chart names its readings and the linearity", () => {
  const v = decodePower(view());
  assert.ok(v !== null);
  assert.equal(curveName(v), "Power curve, 3 readings, linearity error 1.9 percent at 50 percent");
});

test("S12-C5, C10: the step fires through the one host command, Use is the correction step's press, nothing pops open", () => {
  const hook = source("hooks/usePower.ts");
  assert.ok(hook.includes('"connector_fire_test"'));
  assert.ok(!hook.includes("connector_send") && !hook.includes("connector_write_settings"), "the scale never goes to the controller");
  const step = source("components/machinePane/PowerStep.tsx");
  assert.ok(step.includes('pressLabel="Use"') && step.includes("use_scale"));
  assert.ok(!/Dialog|Popover|toast|Toast/.test(step), "nothing pops open and no success notice");
  assert.ok(step.includes("Laser state not confirmed"));
  const tab = source("components/machinePane/SetupTab.tsx");
  assert.ok(tab.includes("power.stop()"), "the footer Stop ends a step that fires");
});

test("S12-C1: a ramp bar decodes with its flag and is named a power ramp; an ordinary grid is not", () => {
  const axis = (param: string, count: number) => ({ param, offered: ["power", "speed", "passes"], min: 5, max: 50, count });
  const bar = (extra: Record<string, unknown>) => ({
    group: null, id: null, lasered: false, kind: "cut", material: null, materials: [],
    shared: [{ param: "speed", value: 3000 }], crosshatch: null, dither: null, picture: null,
    cell_mm: 10, columns: axis("power", 10), rows: axis("speed", 1), width_mm: 100, height_mm: 20,
    max_feed_mm_min: 6000, invalid: null, fit: null, ...extra,
  });
  const ramp = decodeTestGridView(bar({ ramp: true }));
  assert.ok(ramp !== null && ramp.ramp);
  assert.equal(barName(ramp), "Test grid options, power ramp");
  const plain = decodeTestGridView(bar({}));
  assert.ok(plain !== null && !plain.ramp);
  assert.equal(barName(plain), "Test grid");
});

test("S12-C1, C2: the Rows strip has a None choice that hides Min, Max and Count, and the clamp line is the bar's own notice", () => {
  const bar = source("components/TestGridBar.tsx");
  assert.ok(bar.includes('"none" as const, label: "None", width: 48'));
  assert.ok(bar.includes("ramp ? null"), "a ramp's Rows unit has no Min, Max or Count");
  assert.ok(bar.includes("tool.pressNotice ?? view.fit"), "the clamp line shows in the existing alert line");
  const block = source("components/panel/TestGridBlock.tsx");
  assert.ok(block.includes('"none"') && block.includes("ramp ? null"));
});

test("S12-C4: the ramp block places a ramp through the tool and stores the two picks on the press", () => {
  const block = source("components/machinePane/RampBlock.tsx");
  assert.ok(block.includes("Place a ramp") && block.includes("power.placeRamp()"));
  assert.ok(block.includes('"Lowest square that marks"') && block.includes('"First square that gets no darker"'));
  assert.ok(block.includes('word: "None", width: 64') && block.includes('word: "All darker", width: 88'));
  assert.ok(block.includes('event: "pick_floor"') && block.includes('event: "pick_saturation"'));
  assert.ok(block.includes('role="radiogroup"') && block.includes("onClick={() => onPick(cell)}"), "a pick is a press, arrows only move the focus");
  assert.ok(!/Dialog|Popover|toast|Toast/.test(block), "nothing pops open and no success notice");
  assert.ok(source("components/machinePane/PowerStep.tsx").includes("<RampBlock"));
  const v = decodePower(view({ ramp: { line: "Ramp T7K2 · 10 squares, 5 to 50 % at 3,000 mm/min", squares: [5, 10], place: { enabled: false, cause: "Not a laser page" }, floor: 5, saturation: null, picks: "Marks from 5 %" } }));
  assert.equal(v?.ramp.place.cause, "Not a laser page");
  assert.equal(decodePower(JSON.stringify({ available: true })), null, "a view without the ramp block is not this build's");
});

test("S12-C7: a ramp's Start is refused on a door, an alarm and no status; the app never claims what only the connector sees", () => {
  const status = (name: string, detail: string | null = null) => ({ state: { name }, detail }) as never;
  assert.equal(rampStartRefusal(null), "Not started: no recent status from the controller.");
  assert.equal(rampStartRefusal(status("Idle", "Controller state: Door")), "Not started: the door is open.");
  assert.equal(rampStartRefusal(status("Alarm")), "Not started: the machine is in Alarm.");
  assert.equal(rampStartRefusal(status("Idle")), null);
  assert.ok(source("hooks/useMachineControls.ts").includes("rampStartRefusal"));
  const hook = source("hooks/usePower.ts");
  assert.ok(!hook.includes("laser_off") && !hook.includes("stale:"), "no hardcoded laser mode or staleness");
  assert.ok(hook.includes("no_status"));
});

test("S12-C12: the stored results are a read-only line under the first head's Power field", () => {
  const group = source("components/workbench/HeadsGroup.tsx");
  assert.ok(group.includes("heads.results"));
  assert.ok(source("lib/machinesView.ts").includes("results?: string"));
});
