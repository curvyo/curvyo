// `specs/bkdk-canonical-machine-interface` slice 2 in the front end: the texts of the Outputs group
// (S2-C14), the entries its line writes (S2-C1, S2-C2) and the kind text of a switch add-on.

import assert from "node:assert/strict";
import { test } from "node:test";

import { endFailedText, kindText, pauseText, resumeWithoutLabel } from "../src/lib/addonsView.ts";
import {
  type OutputRow,
  type OutputsView,
  entryOf,
  formOf,
  greyedTip,
  hookStrip,
  levelRefusal,
  lostOutputsWrite,
  lowestUnused,
  newForm,
  notSwitched,
  outputDetail,
  outputName,
  outputsCount,
  outputsFailure,
  switchValue,
} from "../src/lib/outputsView.ts";

const relay: OutputRow = {
  output: 2,
  name: "",
  title: "Output 2",
  shown: "Unknown",
  kind: "digital",
  target: "hook",
  hook: "relay",
  pin: null,
  safe: 0,
  timing: "Between moves",
  air: false,
  control: "switch",
  value: null,
};
const air: OutputRow = { ...relay, output: 1, name: "Air pump", title: "Air pump", kind: "analog", hook: "air", control: "level", air: true };
const light: OutputRow = { ...relay, output: 3, hook: "", pin: 3, safe: null, target: "pin", timing: "With the motion", control: "none" };

test("S2-C14: a row reads with its name or number, its target, its timing and its safe value", () => {
  assert.equal(outputName(relay), "Output 2");
  assert.equal(outputName(air), "Air pump");
  assert.equal(outputDetail(relay), "Hook relay · Between moves · Safe off");
  assert.equal(outputDetail(air), "Hook air · Between moves · Safe 0 %");
  assert.equal(outputDetail(light), "Pin 3 · With the motion");
  const view: OutputsView = { connector: "workshop-pi", owner: true, rows: [air, relay, light], free_hooks: [] };
  assert.equal(outputsCount(view), "workshop-pi · 3");
});

test("S2-C1, S2-C2: the new line takes the lowest unused number and writes the entry the config reads", () => {
  assert.equal(lowestUnused([air, light]), 2);
  const view: OutputsView = { connector: "pi", owner: true, rows: [air], free_hooks: ["relay"] };
  const form = newForm(view);
  assert.deepEqual(entryOf(form), { output: 2, kind: "digital", target: { hook: { id: "relay", safe: 0 } } });
  assert.deepEqual(entryOf({ ...form, name: "Relay", safe: "100" }), {
    output: 2,
    name: "Relay",
    kind: "digital",
    target: { hook: { id: "relay", safe: 100 } },
  });
  assert.deepEqual(entryOf({ ...formOf(light), name: "Light" }), { output: 3, name: "Light", kind: "digital", target: { pin: { number: 3 } } });
  assert.deepEqual(entryOf(formOf(air)).target, { hook: { id: "air", safe: 0 } });
});

test("S2-C12, S2-C14: the hand switch values and the failure lines", () => {
  assert.equal(switchValue(true), 100);
  assert.equal(switchValue(false), 0);
  assert.equal(notSwitched("exit 1"), "Not switched: exit 1");
  const view: OutputsView = { connector: "pi", owner: true, rows: [], free_hooks: [] };
  assert.equal(outputsFailure(view), null);
  assert.equal(outputsFailure({ ...view, write: { state: "writing" } }), null);
  assert.equal(outputsFailure({ ...view, write: { state: "invalid", text: "outputs[1].output: 3 is also outputs[0]" } }), "outputs[1].output: 3 is also outputs[0]");
  assert.equal(outputsFailure({ ...view, write: { state: "lost" } }), "Not saved: Connection lost");
});

test("S2-C14: a switch add-on reads Switch, on/off in the Connection group", () => {
  assert.equal(kindText({ id: "relay", kind: "switch", flow: false, usable: true }), "Switch, on/off");
});

test("S2-C14: the pause and end words name a switch add-on by its id, the air pump as before", () => {
  const list = [
    { id: "air", kind: "air-pump", flow: true, usable: true },
    { id: "relay", kind: "switch", flow: false, usable: true },
  ];
  assert.equal(pauseText({ id: "relay", cause: "exit 1" }, list), "Paused: relay hook failed (exit 1)");
  assert.equal(pauseText({ id: "relay", cause: "timed out" }, list), "Paused: relay hook timed out");
  assert.equal(pauseText({ id: "air", cause: "exit 1" }, list), "Paused: Air pump hook failed (exit 1)");
  assert.equal(endFailedText("relay", list), "relay hook failed at job end");
  assert.equal(endFailedText("air", list), "Air pump hook failed at job end: check the pump");
  assert.equal(resumeWithoutLabel("relay", list), "Resume without relay");
  assert.equal(resumeWithoutLabel("air", list), "Resume without the air pump");
});

test("S2-C14: a failed write leads with the act, a lost link outlives the group, a level is 0 to 100", () => {
  const view: OutputsView = { connector: "pi", owner: true, rows: [], free_hooks: [], write: { state: "invalid", text: "outputs[0].output: 3 is also outputs[1]" } };
  assert.equal(outputsFailure(view, "Not deleted"), "Not deleted: outputs[0].output: 3 is also outputs[1]");
  assert.equal(outputsFailure({ ...view, write: { state: "changed" } }, "Not saved"), "Changed by another owner. Nothing was stored.");
  assert.equal(outputsFailure({ ...view, write: { state: "lost" } }, "Not deleted"), "Not deleted: Connection lost");
  assert.equal(lostOutputsWrite({ key: "outputs", state: "lost" }), "Not saved: Connection lost");
  assert.equal(lostOutputsWrite({ key: "program_header", state: "lost" }), null);
  assert.equal(lostOutputsWrite(null), null);
  assert.equal(levelRefusal("40"), null);
  assert.equal(levelRefusal("101"), "0 to 100");
  assert.equal(levelRefusal(""), "0 to 100");
  assert.equal(levelRefusal("4.5"), "0 to 100");
});

test("S2-C14: the Hook strip keeps the row's own hook so a pick can be taken back", () => {
  const view: OutputsView = { connector: "pi", owner: true, rows: [relay], free_hooks: ["light"] };
  assert.deepEqual(hookStrip(view, "relay", "relay"), ["light", "relay"]);
  assert.deepEqual(hookStrip(view, "relay", "light"), ["light", "relay"]);
  assert.deepEqual(hookStrip(view, "", ""), ["light"]);
});

test("S2-C14: a greyed cell's tooltip is its name, then the cause", () => {
  assert.equal(greyedTip("Output 2 On", "A job is running"), "Output 2 On\nA job is running");
  assert.equal(greyedTip("Output 2 On", null), "");
});
