import assert from "node:assert/strict";
import { test } from "node:test";

import {
  STEPS,
  decodeSetupView,
  openingTab,
  questionsOf,
  rigidityFor,
  stepAnswered,
  stepAnswers,
  stepFooter,
  stepSummary,
  writeName,
} from "../src/lib/machineSetupView.ts";

test("S1b-C1: five steps (Test runs is slice 4b), each question skippable through I don't know", () => {
  assert.deepEqual(STEPS, ["look", "drives", "limits", "values", "test"]);
  assert.equal(stepFooter(1), "Step 2 of 5");
  assert.deepEqual(questionsOf("look", false), ["kind", "kinematics"]);
  assert.deepEqual(questionsOf("drives", false), ["drive_x", "drive_y"]);
  assert.deepEqual(questionsOf("drives", true), ["drive_x", "drive_y", "drive_z", "rigidity"]);
  assert.deepEqual(questionsOf("values", true), []);
  assert.equal(stepAnswered("look", true, { kind: "mill_light" }), false, "Next is greyed until everything is answered");
  assert.equal(stepAnswered("look", true, { kind: "mill_light", kinematics: "gantry" }), true);
  // I don't know keeps what was picked and guesses the rest.
  assert.deepEqual(stepAnswers("look", true, { kind: "mill_heavy" }, "unknown"), { kind: "mill_heavy", kinematics: "unknown" });
  assert.deepEqual(stepAnswers("look", true, { kind: "mill_heavy" }, "leave"), { kind: "mill_heavy" });
  assert.deepEqual(stepAnswers("limits", false, {}, "unknown"), { limit_switches: "unknown" });
});

test("S1b-C1: a done step is one line, the frame is prefilled from the mill's class", () => {
  assert.equal(stepSummary("look", true, { kind: "mill_light", kinematics: "gantry" }), "Moving gantry · light desktop");
  assert.equal(
    stepSummary("drives", true, { drive_x: "belt", drive_y: "belt", drive_z: "lead_screw", rigidity: "light" }),
    "Belt X Y · lead screw Z · light frame",
  );
  assert.equal(stepSummary("drives", false, { drive_x: "belt", drive_y: "belt" }), "Belt X Y");
  assert.equal(stepSummary("look", false, { kind: "unknown", kinematics: "unknown" }), "Not known");
  assert.equal(stepSummary("limits", false, { limit_switches: "yes" }), "Limit switches: yes");
  assert.equal(rigidityFor("mill_heavy"), "rigid");
  assert.equal(rigidityFor("diode"), undefined);
});

test("S1b-C10: Write names its count", () => {
  assert.equal(writeName(6), "Write 6 proposed settings");
  assert.equal(writeName(1), "Write 1 proposed setting");
});

test("S1b-C14: a member has no Set up tab and opens Settings; an owner opens Set up until answers exist", () => {
  assert.equal(decodeSetupView('{"available":false}'), null);
  assert.equal(decodeSetupView("nonsense"), null);
  assert.equal(openingTab(null, false, false), "settings", "a member");
  assert.equal(openingTab("setup", false, false), "settings", "a remembered tab the viewer cannot use");
  assert.equal(openingTab(null, true, false), "setup", "first open, no answers");
  assert.equal(openingTab(null, true, true), "jog", "first open, answers exist (S4-C2)");
  assert.equal(openingTab("settings", true, false), "settings", "the remembered tab wins");
});
