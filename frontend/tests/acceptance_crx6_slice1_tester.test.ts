// Independent tester cases for `specs/crx6-connector-three-ways` slice 1: the page's pure helpers
// (criteria 3, 4, 8, 9 and 6 as far as they are text and rules).
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import {
  DEFAULT_FORM,
  type Form,
  type HostSettings,
  formOf,
  hostOf,
  setupBlocked,
  tomlBody,
} from "../src/lib/connectorLaunch.ts";
import { applyCause, failureText, freshForm, slotText } from "../src/lib/connectorSetup.ts";

const FIXTURES = new URL("../../curvyo-connector-io/tests/fixtures/config/launch_0169/", import.meta.url);
const read = (file: string): string => readFileSync(new URL(file, FIXTURES), "utf8");

test("criterion 4: every golden of the start form is the copy text, Laser and Mill alike", () => {
  const stems = readdirSync(FIXTURES)
    .filter((n) => n.endsWith(".toml"))
    .map((n) => n.slice(0, -5));
  assert.ok(stems.length >= 8);
  for (const stem of stems) {
    const settings: HostSettings = { network: null, advertise: true, spindle: false, ...JSON.parse(read(`${stem}.settings.json`)) };
    // The copy text names the machine "Diode laser" for a fresh file; a golden with its own name is skipped.
    const text = tomlBody(formOf(settings), "Diode laser");
    assert.equal(text, read(`${stem}.toml`), stem);
    assert.equal(text?.includes("spindle = true"), settings.spindle && (settings.network !== null || settings.port !== null) , stem);
  }
});

test("criterion 4: Laser never writes a spindle key, Mill writes it for serial and network", () => {
  const serial: Form = { ...DEFAULT_FORM, controller: "serial", port: "/dev/ttyUSB0" };
  const network: Form = { ...DEFAULT_FORM, controller: "network", host: "10.0.0.5", networkPort: "23" };
  for (const base of [serial, network]) {
    assert.equal(tomlBody(base, "x")?.includes("spindle"), false);
    assert.equal(tomlBody({ ...base, machineKind: "mill" }, "x")?.includes("spindle = true"), true);
    assert.equal(hostOf({ ...base, machineKind: "mill" })?.spindle, true);
    assert.equal(hostOf(base)?.spindle, false);
  }
});

test("criterion 8: Apply is greyed for every state that holds a job or moves the machine", () => {
  for (const s of ["Receiving", "Ready", "Running", "Paused", "Jogging", "Framing", "Focusing", "Pulsing"]) {
    assert.equal(setupBlocked(s), true, s);
    const moving = ["Jogging", "Framing", "Focusing", "Pulsing"].includes(s);
    assert.equal(applyCause({ issue: null, stateName: s, linkLost: false }), moving ? "The machine is moving" : "A job is running", s);
  }
  assert.equal(setupBlocked("Idle"), false);
  assert.equal(applyCause({ issue: null, stateName: "Idle", linkLost: false }), null);
});

test("criterion 3: a refusal keeps the connector's words and names the field; a busy answer shows its reason", () => {
  assert.equal(
    failureText({ kind: "refused", field: "controller.port", text: "controller.port: must not be empty" }),
    "Port: must not be empty",
  );
  assert.equal(failureText({ kind: "busy", text: "reason of the connector" }), "reason of the connector");
  assert.equal(failureText({ kind: "shown", view: { kind: "absent" } }), null);
});

test("criterion 6: Not set up yet only for a maintenance connector; fresh form takes the machine name", () => {
  assert.equal(slotText({ maintenance: true, changed: true }), "Not set up yet");
  assert.equal(slotText({ maintenance: false, changed: false }), "");
  assert.equal(freshForm({ ...DEFAULT_FORM, machineKind: "mill" }, "Shop mill").machineKind, "mill");
});
