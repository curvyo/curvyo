// `specs/0173-connector-network` slice 1b and the Announce switch, criteria 29 to 36 and 38 to 40:
// the pure logic of the Network machine pick. The goldens are those of the Rust side
// (`curvyo-connector-io/tests/fixtures/config/launch_0169/`).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
  DEFAULT_FORM,
  type Form,
  type HostSettings,
  advancedChanged,
  appliesAtNextStart,
  controllerValue,
  formOf,
  hostOf,
  issueOf,
  pickPort,
  portRows,
  rangeText,
  splitHostPaste,
  startCause,
  tomlBody,
} from "../src/lib/connectorLaunch.ts";

const FIXTURES = new URL("../../curvyo-connector-io/tests/fixtures/config/launch_0169/", import.meta.url);
const settings = (name: string): HostSettings => ({
  network: null,
  advertise: true,
  spindle: false,
  ...JSON.parse(readFileSync(new URL(`${name}.settings.json`, FIXTURES), "utf8")),
});
const golden = (name: string) => readFileSync(new URL(`${name}.toml`, FIXTURES), "utf8");

const net: Form = { ...DEFAULT_FORM, controller: "network", host: "192.168.1.50", networkPort: "23" };

test("criterion 29 and 30: Network machine writes grbl-tcp, and a file reads back into the pick", () => {
  const sent = hostOf(net);
  assert.deepEqual([sent?.network, sent?.port], [{ host: "192.168.1.50", port: 23 }, null]);
  assert.equal(tomlBody(net, "Diode laser"), golden("network_default"));
  assert.equal(tomlBody(net, "x")?.includes("baud"), false);
  const back = formOf(settings("network_default"));
  assert.deepEqual([back.controller, back.host, back.networkPort], ["network", "192.168.1.50", "23"]);
  const all = formOf(settings("network_all"));
  assert.equal(tomlBody(all, "Diode laser"), golden("network_all"));
  assert.equal(tomlBody(formOf(settings("fake_silent")), "Diode laser"), golden("fake_silent"));
});

test("criterion 31: Start waits for a host and a port, and Port has no default (NW3)", () => {
  assert.equal(DEFAULT_FORM.networkPort, "");
  const empty = pickPort(DEFAULT_FORM, "network");
  assert.equal(issueOf(empty), "networkHost");
  assert.equal(startCause("networkHost"), "No host");
  assert.equal(issueOf({ ...empty, host: "laser" }), "noPort");
  assert.equal(startCause("noPort"), "No port");
  for (const bad of ["0", "65536", "x", "-1", "2 3"]) {
    const issue = issueOf({ ...net, networkPort: bad });
    assert.equal(issue, "networkPort", bad);
    assert.equal(startCause("networkPort"), "Port is invalid");
  }
  assert.equal(rangeText("networkPort"), "1 to 65535");
  assert.equal(issueOf({ ...net, host: "a b" }), "hostInvalid");
  assert.equal(issueOf({ ...net, host: "host:23" }), "hostInvalid");
  assert.equal(issueOf({ ...net, host: "2001:db8::5" }), null);
  assert.equal(issueOf(net), null);
  assert.equal(tomlBody({ ...net, networkPort: "" }, "x"), null);
});

test("criterion 32: a pasted host:port splits in one step", () => {
  assert.deepEqual(splitHostPaste("192.168.1.50:23"), { host: "192.168.1.50", port: "23" });
  assert.deepEqual(splitHostPaste("name:23"), { host: "name", port: "23" });
  assert.deepEqual(splitHostPaste("[2001:db8::5]:23"), { host: "2001:db8::5", port: "23" });
  assert.deepEqual(splitHostPaste("[2001:db8::5]"), { host: "2001:db8::5" });
  assert.deepEqual(splitHostPaste("2001:db8::5"), { host: "2001:db8::5" });
  assert.deepEqual(splitHostPaste(" laser.local "), { host: "laser.local" });
  assert.deepEqual(splitHostPaste("fe80::1%eth0"), { error: "Zone ids are not supported" });
  assert.deepEqual(splitHostPaste("[fe80::1%eth0]:23"), { error: "Zone ids are not supported" });
});

test("criterion 33: the pick reads Controller, lists the network machine before the fake one", () => {
  assert.equal(startCause("serialPort"), "No controller");
  assert.equal(controllerValue(net), "Network machine");
  assert.equal(controllerValue(DEFAULT_FORM), "none");
  const rows = portRows(["/dev/ttyUSB0"], net);
  assert.deepEqual(
    rows.map((r) => [r.name, r.detail]),
    [
      ["/dev/ttyUSB0", ""],
      ["Other port…", ""],
      ["Network machine", "192.168.1.50:23"],
      ["Fake controller (no machine)", ""],
    ],
  );
  assert.equal(portRows([], { ...net, host: "2001:db8::5" })[1].detail, "[2001:db8::5]:23");
  assert.equal(portRows([], DEFAULT_FORM)[1].detail, "");
});

test("criterion 34: Host and Port are kept while another controller is chosen", () => {
  const serial = pickPort(net, "port:/dev/ttyUSB0");
  assert.deepEqual([serial.controller, serial.host, serial.networkPort, serial.baud], ["serial", "192.168.1.50", "23", 115_200]);
  assert.equal(hostOf(serial)?.network, null);
  assert.equal(pickPort(serial, "network").host, "192.168.1.50");
  assert.deepEqual(advancedChanged({ ...net, homingTimeout: 300 }), ["Homing timeout"]);
  assert.equal(issueOf({ ...net, baud: 0 }), null, "a baud rate does not concern a network machine");
  assert.equal(issueOf({ ...net, homingTimeout: 9 }), "homingTimeout");
});

test("criterion 36: the copied text is format 3 for grbl-tcp or advertise = false, and 2 otherwise", () => {
  const serial: Form = { ...DEFAULT_FORM, controller: "serial", port: "/dev/ttyUSB0" };
  assert.ok(tomlBody(serial, "x")?.startsWith("format = 2\n"));
  assert.ok(tomlBody(net, "x")?.startsWith("format = 3\n"));
  const quiet = tomlBody({ ...serial, advertise: false }, "x");
  assert.ok(quiet?.startsWith("format = 3\n"));
  assert.ok(quiet?.includes('log_level') === false && quiet.includes("advertise = false\n"));
  assert.equal(tomlBody(serial, "x")?.includes("advertise"), false, "on writes no key");
  assert.ok(tomlBody({ ...net, homingTimeout: 300 }, "x")?.includes("homing_timeout_s = 300"));
});

test("criterion 38 to 40: the Announce switch is sent, kept, and a change applies at the next start", () => {
  const serial: Form = { ...DEFAULT_FORM, controller: "serial", port: "/dev/ttyUSB0" };
  assert.equal(DEFAULT_FORM.advertise, true);
  assert.equal(hostOf({ ...serial, advertise: false })?.advertise, false);
  assert.equal(formOf(settings("fake_silent")).advertise, false);
  assert.equal(appliesAtNextStart({ ...serial, advertise: false }, serial), true);
  assert.equal(appliesAtNextStart(serial, serial), false);
  // The value stays in the form while Reachable is off, and so in the file.
  assert.equal(tomlBody({ ...serial, advertise: false, reachable: false }, "x")?.includes("advertise = false"), true);
});
