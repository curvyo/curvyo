// `specs/3q0n-machine-setup-and-jog` slice 11: the Calibrate step as far as the shell decides it:
// the decoders of the session's view and actions, the words, and the wiring a source check can see
// (the one write with its reason, the footer Stop, no success notice, nothing popping open). The
// rules (the proposal, the legs, the discards) are Rust's and tested there; nothing here waits.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
  CALIBRATE_TITLE,
  calibrateFooter,
  decodeCalibrate,
  decodeCalibrateActions,
} from "../src/lib/calibrateView.ts";
import { CONFIRM_GUARD_MS, resultLine } from "../src/lib/correctionView.ts";
import { STEPS, stepFooter } from "../src/lib/machineSetupView.ts";

const source = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");

const control = { enabled: true, cause: null, busy: false };
const view = (extra: Record<string, unknown> = {}) =>
  JSON.stringify({
    available: true,
    mill: true,
    axes: ["X", "Y", "Z"],
    axis: "X",
    commanded: { text: "100.000", error: null },
    travel_line: null,
    power: { text: "10", error: null },
    speed: { text: "1,500", error: null },
    lines: [],
    legs: [],
    mark: control,
    mark_name: "Mark X 100.000 mm",
    measured: { text: "", error: null },
    measured_cause: null,
    again: null,
    result: { kind: "empty", measured_line: null, row: null, differ_line: null, announce: null },
    phase: "setup",
    failure: null,
    summary: "Not calibrated",
    stop: false,
    check_again: false,
    cause: null,
    ...extra,
  });

test("S11-C3: Calibrate is a step after Test runs, titled Calibrate, and the footer counts it", () => {
  assert.equal(CALIBRATE_TITLE, "Calibrate");
  assert.equal(STEPS.length, 5, "the base steps are unchanged: Calibrate is added by the tab");
  const tab = source("components/machinePane/SetupTab.tsx");
  assert.match(tab, /\.\.\.STEPS,\s*"calibrate"/);
  assert.equal(calibrateFooter(stepFooter(5, 8), decodeCalibrate(view())), "Step 6 of 8");
  assert.equal(calibrateFooter(stepFooter(5, 8), decodeCalibrate(view({ phase: "marking" }))), "Step 6 of 8 · Marking X");
});

test("S11-C3: a member's view is not available and decodes to nothing", () => {
  assert.equal(decodeCalibrate('{"available":false}'), null);
  assert.equal(decodeCalibrate("garbage"), null);
  assert.equal(decodeCalibrate(view())?.axes.length, 3);
});

test("S11-C4, C5, C8: the session's actions decode in order, anything else is no action", () => {
  const actions = decodeCalibrateActions(
    JSON.stringify({ actions: [{ do: "move" }, { do: "job", name: "Calibrate X 100 mm", text: "G21", dialect: "gcode", mode: "x" }, { do: "cancel" }, { do: "write", rows: [{ key: "$100" }], reason: "calibration" }] }),
  );
  assert.deepEqual(
    actions.map((a) => a.do),
    ["move", "job", "cancel", "write"],
  );
  assert.deepEqual(decodeCalibrateActions("{}"), []);
  assert.deepEqual(decodeCalibrateActions(undefined), []);
});

test("S11-C7: the result slot says Within tolerance and the second-measurement words come from the core", () => {
  const within = decodeCalibrate(view({ result: { kind: "within", measured_line: null, row: null, differ_line: null, announce: null } }));
  assert.equal(resultLine(within!.result), "Within tolerance, no change proposed");
  const differ = decodeCalibrate(
    view({ result: { kind: "differ", measured_line: null, row: null, differ_line: "The two measurements differ by 0.300 mm", announce: null } }),
  );
  assert.equal(resultLine(differ!.result), "The two measurements differ by 0.300 mm");
  assert.equal(resultLine(decodeCalibrate(view())!.result), null);
  assert.equal(CONFIRM_GUARD_MS, 400);
});

test("S11-C8: the only write is the hook's, with the reason the session named, and the press waits for no timer", () => {
  const hook = source("hooks/useCalibrate.ts");
  assert.match(hook, /connector_write_settings/);
  assert.match(hook, /reason: action\.reason/);
  assert.doesNotMatch(hook, /setTimeout\([^)]*connector_write_settings/);
  for (const file of ["components/machinePane/CalibrateStep.tsx", "components/machinePane/CorrectionStep.tsx"]) {
    assert.doesNotMatch(source(file), /connector_write_settings|invoke\(/, file);
  }
  // No Calibrate button on the Settings tab's rows (Frage 41gw): the rows know nothing of it.
  assert.doesNotMatch(source("components/machinePane/SettingRows.tsx"), /[Cc]alibrate/);
  assert.doesNotMatch(source("components/machinePane/SettingsTab.tsx"), /[Cc]alibrate/);
});

test("S11-C9: leaving the step, closing the pane and Stop tell the session", () => {
  const hook = source("hooks/useCalibrate.ts");
  assert.match(hook, /event: "back"/);
  assert.match(hook, /event: "stop"/);
  const tab = source("components/machinePane/SetupTab.tsx");
  assert.match(tab, /wasCalibrating\.current && current !== "calibrate"\) calibrateSend\.current\(\{ event: "back" \}\)/);
  // The effect depends on the step alone: a new `send` every render must not re-run it.
  assert.match(tab, /wasCalibrating\.current = current === "calibrate";\s*\}, \[current\]\);/);
});

test("no success notice and nothing pops open: the step has no toast, dialog or hint label", () => {
  for (const file of ["components/machinePane/CalibrateStep.tsx", "components/machinePane/CorrectionStep.tsx", "hooks/useCalibrate.ts"]) {
    const text = source(file);
    assert.doesNotMatch(text, /toast|ActionNotice|Dialog|Popover|\bTip:/i, file);
  }
});
