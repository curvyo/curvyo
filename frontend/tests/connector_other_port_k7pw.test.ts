import assert from "node:assert/strict";
import { test } from "node:test";

import { DEFAULT_FORM, formOf, hostOf, issueOf, pickPort, portRows, startButton, typePort } from "../src/lib/connectorLaunch.ts";

// `specs/0169-connector-launch` criterion 29 (Frage k7pw, answer A).

test("c29: Other port… stands after the detected ports and before Network machine", () => {
  const names = (ports: string[]) => portRows(ports, DEFAULT_FORM).map((r) => r.name);
  assert.deepEqual(names(["/dev/ttyUSB0"]), ["/dev/ttyUSB0", "Other port…", "Network machine", "Fake controller (no machine)"]);
  assert.deepEqual(names([]), ["Other port…", "Network machine", "Fake controller (no machine)"]);
});

test("c29: a typed path is the serial port and Start is enabled", () => {
  const form = typePort(DEFAULT_FORM, "  /dev/pts/8 ");
  assert.deepEqual([form.controller, form.port], ["serial", "/dev/pts/8"]);
  assert.equal(startButton({ status: "notRunning", working: null, issue: issueOf(form), jobRunning: false }).enabled, true);
  assert.equal(hostOf(form)?.port, "/dev/pts/8");
});

test("c29: picking the row or committing blank text changes nothing", () => {
  assert.equal(pickPort(DEFAULT_FORM, "other"), DEFAULT_FORM);
  assert.equal(typePort(DEFAULT_FORM, "   "), DEFAULT_FORM);
});

test("c29: a typed port read back from the file stays chosen and reads Not found", () => {
  const settings = hostOf(typePort(DEFAULT_FORM, "/dev/pts/8"));
  assert.ok(settings);
  const back = formOf(settings);
  assert.deepEqual(portRows([], back)[0], { id: "port:/dev/pts/8", name: "/dev/pts/8", detail: "Not found" });
});
