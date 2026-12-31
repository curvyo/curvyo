// `specs/crx6-connector-three-ways` slice 1, the page's side: Laser or Mill in the form and in the
// browser's copy text (parity with the goldens of `launch_0169/`), the Name row's rule, the words
// of the Apply slot, the causes that grey Apply and the failure line. The decision what the form is
// (editable, a member's text, a foreign controller) is the host's and tested there.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import {
  DEFAULT_FORM,
  type Form,
  type HostSettings,
  formOf,
  hostOf,
  issueOf,
  kindOfFamily,
  nameValid,
  seedForm,
  setupBlocked,
  tomlBody,
} from "../src/lib/connectorLaunch.ts";
import {
  NOT_APPLIED,
  NOT_SET_UP_YET,
  applyCause,
  failureText,
  fieldIssue,
  freshForm,
  frozenFrom,
  mergeDraft,
  readFailureText,
  slotText,
} from "../src/lib/connectorSetup.ts";

const FIXTURES = new URL("../../curvyo-connector-io/tests/fixtures/config/launch_0169/", import.meta.url);
const settings = (name: string): HostSettings => ({
  network: null,
  advertise: true,
  spindle: false,
  ...JSON.parse(readFileSync(new URL(`${name}.settings.json`, FIXTURES), "utf8")),
});

test("criterion 4: the copy text of a Mill is the golden file the app writes, serial and network", () => {
  const goldens = readdirSync(FIXTURES).filter((n) => n.startsWith("mill_") && n.endsWith(".toml"));
  assert.equal(goldens.length, 2);
  for (const file of goldens) {
    const name = file.slice(0, -".toml".length);
    const form = formOf(settings(name));
    assert.equal(form.machineKind, "mill", name);
    assert.equal(tomlBody(form, "Diode laser"), readFileSync(new URL(file, FIXTURES), "utf8"), name);
  }
});

test("criterion 4: Laser writes no spindle key and the form always sends the flag", () => {
  const serial: Form = { ...DEFAULT_FORM, controller: "serial", port: "/dev/ttyUSB0" };
  assert.equal(tomlBody(serial, "x")?.includes("spindle"), false);
  assert.equal(hostOf(serial)?.spindle, false);
  const mill: Form = { ...serial, machineKind: "mill" };
  assert.equal(hostOf(mill)?.spindle, true);
  assert.equal(tomlBody(mill, "x")?.includes("spindle = true"), true);
  // The fake controller keeps the kind too (`specs/0177` UX review 6): it stands for either.
  assert.equal(tomlBody({ ...DEFAULT_FORM, controller: "fake", machineKind: "mill" }, "x")?.includes("spindle = true"), true);
  assert.equal(tomlBody({ ...DEFAULT_FORM, controller: "fake" }, "x")?.includes("spindle"), false);
});

test("criterion 4: a fresh form takes Mill from a CNC body and Laser from any other", () => {
  assert.equal(kindOfFamily("cnc"), "mill");
  for (const family of ["laser", "plotter", "embroidery", ""]) assert.equal(kindOfFamily(family), "beam");
  assert.equal(seedForm("", 115_200, [], "mill").machineKind, "mill");
});

test("criterion 3: the name goes to the host only for another computer's connector", () => {
  const form: Form = { ...DEFAULT_FORM, controller: "fake", name: "Pi laser" };
  assert.equal(hostOf(form)?.name, null);
  assert.equal(hostOf(form, true)?.name, "Pi laser");
  assert.equal(formOf({ ...settings("fake_default"), name: "Pi laser" }).name, "Pi laser");
});

test("criterion 3: the name follows the label rules and is the first refused row", () => {
  assert.equal(nameValid("Pi laser"), true);
  for (const bad of ["", "a\tb", "x".repeat(65)]) assert.equal(nameValid(bad), false, bad);
  assert.equal(nameValid("ä".repeat(64)), true);
  assert.equal(issueOf({ ...DEFAULT_FORM, controller: "fake", name: "" }, true), "name");
  // Another computer's form has no Listen port: a wrong one is not its issue.
  assert.equal(issueOf({ ...DEFAULT_FORM, controller: "fake", name: "x", listenPort: 0 }, true), null);
  assert.equal(issueOf({ ...DEFAULT_FORM, controller: "fake", listenPort: 0 }), "listenPort");
  assert.equal(fieldIssue("name"), "name");
  assert.equal(fieldIssue("controller.baud"), "baud");
  assert.equal(fieldIssue("log_level"), null);
});

test("criterion 6: a fresh connector's form has the machine's name and no controller yet", () => {
  const form = freshForm({ ...DEFAULT_FORM, machineKind: "mill" }, "Workshop mill");
  assert.equal(form.name, "Workshop mill");
  assert.equal(form.controller, "none");
  assert.equal(issueOf(form, true), "serialPort");
  assert.equal(freshForm(DEFAULT_FORM, "").name, "curvyo-connector");
});

test("criteria 3 and 6: the slot says nothing until something differs", () => {
  assert.equal(slotText({ maintenance: false, changed: false }), "");
  assert.equal(slotText({ maintenance: false, changed: true }), NOT_APPLIED);
  assert.equal(slotText({ maintenance: true, changed: false }), NOT_SET_UP_YET);
  assert.equal(NOT_APPLIED, "Not applied");
  assert.equal(NOT_SET_UP_YET, "Not set up yet");
});

test("criterion 8: Apply is greyed for a held job and for every moving state, with its cause", () => {
  for (const name of ["Receiving", "Ready", "AwaitingLocalStart", "Homing", "Running", "Paused"]) {
    assert.equal(setupBlocked(name), true, name);
  }
  // Which state gives which words is the core's (`c29_the_trash_is_greyed_while_a_job_runs_or_waits_or_the_machine_moves`
  // walks them all, `c58_only_a_changed_machine_row_waits_for_the_machine` is Apply's,
  // `specs/0177` criterion 58): only a change of the machine's rows waits.
  for (const name of ["Jogging", "Framing", "Focusing", "Pulsing"]) {
    assert.equal(setupBlocked(name), true, name);
  }
  for (const name of ["", "NoController", "Idle", "Done", "Alarm"]) assert.equal(setupBlocked(name), false, name);
  assert.equal(applyCause({ issue: null, wait: "", linkLost: false }), null);
  assert.equal(applyCause({ issue: null, wait: "", linkLost: true }), "Not connected");
  // Not connected, then the moving or job cause, then the invalid row.
  assert.equal(applyCause({ issue: "serialPort", wait: "A job is running", linkLost: true }), "Not connected");
  assert.equal(applyCause({ issue: "serialPort", wait: "A job is running", linkLost: false }), "A job is running");
  assert.equal(applyCause({ issue: "serialPort", wait: "", linkLost: false }), "No controller");
  assert.equal(applyCause({ issue: "name", wait: "", linkLost: false }), "Name is invalid");
});

test("criterion 3: a refusal shows the connector's words with the field named", () => {
  assert.equal(
    failureText({ kind: "refused", field: "controller.baud", text: "controller.baud: 0 is not from 1 to 4,000,000" }),
    "Baud rate: 0 is not from 1 to 4,000,000",
  );
  assert.equal(failureText({ kind: "refused", field: null, text: "Set with curvyoctl on this connector" }), "Set with curvyoctl on this connector");
  assert.equal(failureText({ kind: "busy", text: "A job is held or running; the configuration is not changed." }), "A job is held or running; the configuration is not changed.");
  // The form is read again and its member view says it, so the failure line stays empty.
  assert.equal(failureText({ kind: "ownerRequired" }), null);
  assert.equal(failureText({ kind: "maintenanceClosed" }), "Setup window closed: restart the connector to open it again");
  assert.equal(failureText({ kind: "failed", error: { kind: "timedOut" } }), "No answer from the connector in 10 s");
  assert.equal(failureText({ kind: "failed", error: { kind: "keyChanged", stored: "a", presented: "b" } })?.length > 0, true);
  assert.equal(readFailureText({ kind: "failed", error: { kind: "timedOut" } }), "Could not read the connector setup: No answer from the connector in 10 s");
});

test("a read again merges the draft row by row: an untouched row takes the connector's value", () => {
  const old: Form = { ...DEFAULT_FORM, name: "Pi laser", controller: "serial", port: "/dev/ttyUSB0", baud: 115_200 };
  const fresh: Form = { ...old, name: "Bench", port: "/dev/ttyUSB1", baud: 250_000 };
  const draft: Form = { ...old, baud: 9_600 };
  const merged = mergeDraft(draft, old, fresh);
  assert.equal(merged.name, "Bench");
  assert.equal(merged.port, "/dev/ttyUSB1");
  assert.equal(merged.baud, 9_600);
  assert.deepEqual(mergeDraft(old, old, fresh), fresh);
});

test("crx6 slice 2, criterion 15: a refusal of a frozen row reads '<Field>: fixed to this machine at the connector'", () => {
  const reason = "fixed to this machine at the connector";
  for (const [field, label] of [
    ["controller.baud", "Baud rate"],
    ["name", "Name"],
    ["controller.port", "Port"],
    ["controller.spindle", "Machine kind"],
  ] as const) {
    assert.equal(failureText({ kind: "refused", field, text: `${field}: ${reason}` }), `${label}: ${reason}`);
  }
});

test("crx6 slice 2, criterion 12: a fixed machine's frozen rows are the connector's, the other rows keep the draft", () => {
  const base: Form = { ...DEFAULT_FORM, name: "Mill 1", machineKind: "mill", controller: "serial", port: "/dev/ttyUSB0", baud: 250_000 };
  const draft: Form = { ...base, port: "/dev/ttyUSB9", baud: 9_600, name: "Other", machineKind: "beam", requireHome: true, homingTimeout: 300 };
  const shown = frozenFrom(draft, base);
  assert.deepEqual([shown.name, shown.machineKind, shown.port, shown.baud], ["Mill 1", "mill", "/dev/ttyUSB0", 250_000]);
  assert.deepEqual([shown.requireHome, shown.homingTimeout], [true, 300]);
});
