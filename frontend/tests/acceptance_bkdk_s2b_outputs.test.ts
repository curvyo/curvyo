// `specs/bkdk-canonical-machine-interface` slice 2b in the front end: the Output row of an
// operation (S2b-C1, ux-notes 11.2, 11.3), the pin readout and the failure lines of the hand
// switch (S2b-C13, S2b-C14) and the pause line of a restore that failed (S2b-C12).

import assert from "node:assert/strict";
import { test } from "node:test";

import { NO_ADDONS, RESUMING, addonsAnswer, addonsOf, failedOutput, isRestoreFailure, pinsAnswer, restorePauseText, pauseText } from "../src/lib/addonsView.ts";
import { NONE_ID, decodeOutputRow, levelName, outputOfPick, pickName, pickRows } from "../src/lib/operationOutputView.ts";
import { notSwitched } from "../src/lib/outputsView.ts";

const choices = [
  { output: 1, name: "Air pump", detail: "Hook air", analog: true },
  { output: 2, name: "Relay", detail: "Hook relay", analog: false },
  { output: 3, name: "Light", detail: "Pin 3 · mill-grbl writes no M62", analog: false },
];

const row = (over: Record<string, unknown>) => ({ choices, selected: null, label: "Output: None", missing: false, value: { kind: "none" }, ...over });

test("S2b-C1: the row decodes, and a value of the wrong shape decodes to nothing", () => {
  const decoded = decodeOutputRow(row({}));
  assert.ok(decoded);
  assert.equal(decoded?.choices.length, 3);
  assert.equal(decodeOutputRow(null), null);
  assert.equal(decodeOutputRow(undefined), null);
  assert.equal(decodeOutputRow({ ...row({}), value: { kind: "level" } }), undefined);
  assert.equal(decodeOutputRow({ ...row({}), choices: [{ output: "1" }] }), undefined);
  assert.equal(decodeOutputRow({ ...row({}), selected: "2" }), undefined);
});

test("S2b-C1: the open list is None first, then the outputs by number with their target", () => {
  const none = decodeOutputRow(row({}));
  assert.ok(none);
  assert.deepEqual(
    pickRows(none).map((r) => [r.id, r.name, r.detail, r.selected === true]),
    [
      [NONE_ID, "None", "", true],
      ["1", "Air pump", "Hook air", false],
      ["2", "Relay", "Hook relay", false],
      ["3", "Light", "Pin 3 · mill-grbl writes no M62", false],
    ],
    "an output Send would refuse stays pickable, its reason after the target",
  );
  assert.equal(outputOfPick(NONE_ID), 0);
  assert.equal(outputOfPick("2"), 2);
});

test("S2b-C1: the closed pick and its names: On, a level, None", () => {
  const relay = decodeOutputRow(row({ selected: 2, label: "Output: Relay", value: { kind: "on" } }));
  const air = decodeOutputRow(row({ selected: 1, label: "Output: Air pump", value: { kind: "level", pct: 100 } }));
  const none = decodeOutputRow(row({}));
  assert.ok(relay && air && none);
  assert.equal(pickName(relay), "Output: Relay, On");
  assert.equal(pickName(air), "Output: Air pump");
  assert.equal(pickName(none), "Output: None");
  assert.equal(levelName(air), "Air pump level, percent");
  assert.equal(pickRows(relay).find((r) => r.selected)?.id, "2", "the list opens on the picked row");
});

test("S2b-C5: a stored output the machine lacks stays visible and takes a Missing row", () => {
  const lost = decodeOutputRow(row({ selected: 4, label: "Output: Output 4 · missing", missing: true, stored: { name: "Output 4", detail: "Missing" } }));
  assert.ok(lost);
  assert.equal(pickName(lost), "Output: Output 4, missing");
  const rows = pickRows(lost);
  assert.deepEqual(rows[rows.length - 1], { id: "4", name: "Output 4", detail: "Missing", selected: true });
  assert.ok(rows.slice(0, -1).every((r) => r.selected !== true), "only the missing row is the chosen one");
});

test("S2b-C13: the pin values of an Addons push reach the Outputs group", () => {
  const slot = addonsOf({ type: "Addons", addons: [], pins: [{ output: 3, value: 100 }] });
  assert.equal(pinsAnswer(slot), '[{"output":3,"value":100}]');
  assert.equal(pinsAnswer(addonsOf({ type: "Addons", addons: [] })), "", "left out when unknown");
  assert.equal(pinsAnswer(NO_ADDONS), "");
  assert.equal(addonsAnswer(slot), "[]", "the add-on list is the list as before");
});

test("S2b-C14: the failure lines of the hand switch name the connector's words", () => {
  assert.equal(notSwitched("the machine is busy"), "Not switched: the machine is busy");
  assert.equal(notSwitched("error:20"), "Not switched: error:20");
  assert.equal(RESUMING, "Resuming");
});

test("S2b-C12: a restore that failed reads as 'not set back' and a hook that failed in the job as before", () => {
  const list = [{ id: "relay", kind: "switch", flow: false, usable: true }];
  assert.equal(restorePauseText({ id: "relay", cause: "exit 1" }, list), "Paused: relay not set back (exit 1)");
  assert.equal(restorePauseText({ id: "output 3", cause: "error 20" }, list), "Paused: Output 3 not set back (error 20)");
  assert.equal(restorePauseText({ id: "relay", cause: "timed out" }, list), "Paused: relay not set back (timed out)");
  assert.equal(isRestoreFailure({ id: "output 3" }, false), true, "a pin is always a restore");
  assert.equal(isRestoreFailure({ id: "relay" }, false), false, "a hook failed inside the job");
  assert.equal(isRestoreFailure({ id: "relay" }, true), true, "after a hand switch and this app's Resume");
  assert.equal(isRestoreFailure({ id: "relay" }, true, false), false, "a hook that failed in the job and failed again at Resume (qg91 14.6)");
  assert.equal(restorePauseText({ id: "relay", cause: "exit 1" }, list, "Relay"), "Paused: Relay not set back (exit 1)", "the output's config name");
  assert.equal(restorePauseText({ id: "output 3", cause: "error:20" }, list, "Light"), "Paused: Light not set back (error:20)");
  assert.equal(failedOutput({ id: "output 3" }, [{ output: 3, hook: "" }])?.output, 3);
  assert.equal(failedOutput({ id: "relay" }, [{ output: 2, hook: "relay" }])?.output, 2);
  assert.equal(pauseText({ id: "relay", cause: "exit 1" }, list), "Paused: relay hook failed (exit 1)");
});
