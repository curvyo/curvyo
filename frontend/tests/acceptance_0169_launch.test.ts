// `specs/0169-connector-launch` criteria 5, 7, 8, 18, 23, 27 and 28: the pure logic of the
// "Connector program" group. The goldens are those of the Rust side
// (`curvyo-connector-io/tests/fixtures/config/launch_0169/`), so the browser build's text and the
// file the app writes cannot drift apart.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";

import {
  DEFAULT_FORM,
  type Form,
  type HostSettings,
  addressPort,
  addressWithPort,
  advancedChanged,
  fileNameFor,
  formOf,
  formsDiffer,
  formatCount,
  hostOf,
  isThisComputer,
  issueOf,
  jobRuns,
  parseCount,
  programForm,
  pickPort,
  portRows,
  rangeText,
  seedForm,
  controllerValue,
  startButton,
  startCause,
  tomlBody,
  tomlPlace,
  tomlText,
  tomlString,
} from "../src/lib/connectorLaunch.ts";

const FIXTURES = new URL("../../curvyo-connector-io/tests/fixtures/config/launch_0169/", import.meta.url);
const names = (suffix: string) =>
  readdirSync(FIXTURES)
    .filter((n) => n.endsWith(suffix))
    .map((n) => n.slice(0, -suffix.length))
    .sort();
const host = (name: string): HostSettings =>
  ({ network: null, advertise: true, spindle: false, ...JSON.parse(readFileSync(new URL(`${name}.settings.json`, FIXTURES), "utf8")) });

const serial: Form = { ...DEFAULT_FORM, controller: "serial", port: "/dev/ttyUSB0" };

test("the text of the browser build is the file the app writes, for every golden", () => {
  const goldens = names(".toml");
  assert.ok(goldens.length >= 4, `${goldens}`);
  for (const name of goldens) {
    const golden = readFileSync(new URL(`${name}.toml`, FIXTURES), "utf8");
    assert.equal(tomlBody(formOf(host(name)), "Diode laser"), golden, name);
  }
});

test("a setting the connector refuses has the issue and the words the Rust side expects", () => {
  const bad = names(".issue.txt");
  assert.ok(bad.length >= 4, `${bad}`);
  for (const name of bad) {
    const expected = readFileSync(new URL(`${name}.issue.txt`, FIXTURES), "utf8").trim();
    const issue = issueOf(formOf(host(name)));
    assert.ok(issue !== null, name);
    const rust = expected.split(":")[0];
    assert.equal(issue.charAt(0).toUpperCase() + issue.slice(1), rust, name);
    assert.equal(`${rangeText(issue)} / ${startCause(issue)}`, expected.split(": ")[1], name);
    assert.equal(tomlBody(formOf(host(name)), "x"), null, "nothing to copy while a row is refused");
  }
});

test("criterion 8 and 23: the ranges, with the fake controller exempt", () => {
  assert.equal(issueOf(serial), null);
  assert.equal(issueOf({ ...serial, listenPort: 65_536 }), "listenPort");
  assert.equal(issueOf({ ...serial, baud: 0 }), "baud");
  assert.equal(issueOf({ ...serial, baud: 4_000_000 }), null);
  assert.equal(issueOf({ ...serial, homingTimeout: 9 }), "homingTimeout");
  assert.equal(issueOf({ ...serial, homingTimeout: 3600 }), null);
  assert.equal(issueOf({ ...serial, homingTimeout: 0 }), "homingTimeout");
  assert.equal(issueOf({ ...DEFAULT_FORM, controller: "fake", baud: 0, homingTimeout: 0 }), null);
  assert.equal(issueOf(DEFAULT_FORM), "serialPort", "no controller picked");
  assert.equal(issueOf({ ...serial, port: "" }), "serialPort");
  assert.equal(parseCount("115,200"), 115_200);
  assert.equal(parseCount("12x"), null);
  assert.equal(parseCount(""), null);
  assert.equal(formatCount(4_000_000), "4,000,000");
});

test("criterion 7: a change shows against the running connector's rows, and a fake one ignores the baud rate", () => {
  // Which rows wait for the next start is the host's `nextStart` (`specs/0177` criterion 59).
  assert.equal(formsDiffer(serial, serial), false);
  assert.equal(formsDiffer({ ...serial, requireHome: true }, serial), true);
  const fake: Form = { ...DEFAULT_FORM, controller: "fake" };
  assert.equal(formsDiffer({ ...fake, baud: 9600 }, fake), false);
});

test("criterion 5: the port rows keep an unplugged choice first and the fake controller last", () => {
  const detected = ["/dev/ttyUSB0", "/dev/ttyACM0"];
  assert.deepEqual(
    portRows(detected, DEFAULT_FORM).map((r) => r.name),
    ["/dev/ttyUSB0", "/dev/ttyACM0", "Other port…", "Network machine", "Fake controller (no machine)"],
  );
  const gone = { ...serial, port: "/dev/ttyUSB9" };
  const rows = portRows(detected, gone);
  assert.deepEqual([rows[0].name, rows[0].detail], ["/dev/ttyUSB9", "Not found"]);
  assert.equal(rows.at(-1)?.name, "Fake controller (no machine)");
  assert.deepEqual(
    portRows([], DEFAULT_FORM).map((r) => r.id),
    ["other", "network", "fake"],
  );
  const picked = pickPort({ ...gone, baud: 9600, homingTimeout: 300 }, "port:/dev/ttyACM0");
  assert.deepEqual([picked.controller, picked.port, picked.baud, picked.homingTimeout], ["serial", "/dev/ttyACM0", 9600, 300]);
  assert.equal(pickPort(picked, "fake").controller, "fake");
  assert.equal(controllerValue(DEFAULT_FORM), "none");
  assert.equal(controllerValue({ ...serial, port: "/dev/serial/by-id/usb-1a86_USB_Serial-if00-port0" }).startsWith("…"), true);
});

test("criterion 28: the stored port seeds the form once, when it is detected", () => {
  assert.deepEqual(seedForm("/dev/ttyUSB0", 250_000, ["/dev/ttyUSB0"]), { ...DEFAULT_FORM, controller: "serial", port: "/dev/ttyUSB0", baud: 250_000 });
  assert.deepEqual(seedForm("/dev/ttyUSB0", 250_000, []), DEFAULT_FORM);
  assert.deepEqual(seedForm("", 115_200, ["/dev/ttyUSB0"]), DEFAULT_FORM);
});

test("criterion 27: the start form is for an empty or local address, and one port serves both", () => {
  for (const local of ["", " ", "localhost", "127.0.0.1", "127.0.0.1:9000", "::1", "[::1]:9000", "LOCALHOST:7447"]) {
    assert.equal(isThisComputer(local), true, local);
  }
  for (const remote of ["laser.local", "192.168.1.5", "192.168.1.5:7447", "shop:9000"]) {
    assert.equal(isThisComputer(remote), false, remote);
  }
  assert.equal(addressPort("127.0.0.1:9000"), 9000);
  assert.equal(addressPort("localhost"), null);
  assert.equal(addressPort("laser.local:9000"), null);
  assert.equal(addressWithPort("", 7447), "127.0.0.1:7447");
  assert.equal(addressWithPort("localhost", 9000), "localhost:9000");
  assert.equal(addressWithPort("127.0.0.1:7447", 9000), "127.0.0.1:9000");
  assert.equal(addressWithPort("::1", 9000), "[::1]:9000");
});

test("the Start and Stop slot follows the table of UX notes section 5", () => {
  const slot = (status: Parameters<typeof startButton>[0]["status"], rest: Partial<Parameters<typeof startButton>[0]> = {}) =>
    startButton({ status, working: null, issue: null, jobRunning: false, ...rest });
  assert.deepEqual(slot("notRunning"), { label: "Start", name: "Start connector program", enabled: true, busy: false, armed: false, cause: null });
  assert.equal(slot("notRunning", { issue: "baud" }).enabled, false);
  assert.equal(slot("notRunning", { issue: "baud" }).cause, "Baud rate is invalid");
  assert.equal(slot("stoppedUnexpectedly").enabled, true);
  assert.equal(slot("notStarted").label, "Start");
  assert.equal(slot("starting").busy, true);
  assert.equal(slot("notRunning", { working: "start" }).enabled, false);
  assert.deepEqual([slot("running").label, slot("running").enabled, slot("running").armed], ["Stop", true, false]);
  const armed = slot("running", { jobRunning: true });
  assert.deepEqual([armed.armed, armed.name], [true, "Stop connector program and the running job"]);
  const outside = slot("ownerNeeded");
  assert.deepEqual([outside.label, outside.enabled, outside.cause], ["Stop", false, "Started outside Curvyo"]);
  assert.equal(slot("running", { working: "stop" }).busy, true);
});

test("the Advanced fold marks the rows that differ from their defaults", () => {
  assert.deepEqual(advancedChanged(serial), []);
  assert.deepEqual(advancedChanged({ ...serial, homingTimeout: 300, logLevel: "debug" }), ["Homing timeout", "Log level"]);
  assert.deepEqual(advancedChanged({ ...DEFAULT_FORM, controller: "fake", homingTimeout: 300 }), []);
  assert.equal(hostOf(DEFAULT_FORM), null);
});

test("criterion 18: the copied text names the place of the file and only the chosen values", () => {
  assert.equal(tomlPlace("linux"), "~/.local/share/curvyo-connector/connector.toml");
  assert.equal(tomlPlace("macos"), "~/Library/Application Support/curvyo-connector/connector.toml");
  assert.equal(tomlPlace("windows"), "%APPDATA%\\curvyo-connector\\connector.toml");
  assert.equal(tomlPlace("browser", "Mozilla/5.0 (Windows NT 10.0)"), "%APPDATA%\\curvyo-connector\\connector.toml");
  const text = tomlText(serial, "Diode laser", tomlPlace("linux"));
  assert.ok(text?.startsWith("# ~/.local/share/curvyo-connector/connector.toml\nformat = 12\n"));
  assert.equal(tomlText(DEFAULT_FORM, "x", "p"), null);
  assert.equal(tomlString("Marc's laser"), '"Marc\'s laser"');
  assert.equal(tomlString('a"b'), `'a"b'`);
  assert.equal(tomlString("back\\slash"), "'back\\slash'");
  assert.equal(fileNameFor("a\tb"), "ab");
  assert.equal(fileNameFor(" "), "curvyo-connector");
  assert.equal(Array.from(fileNameFor("x".repeat(100))).length, 64);
});

test("criterion 18 and 27: the browser build gets the copy form, another computer's address none, never Start", () => {
  assert.equal(programForm(false, ""), "copy");
  assert.equal(programForm(false, "127.0.0.1"), "copy");
  assert.equal(programForm(true, "laser.local:7447"), null, "`specs/0177` criterion 60");
  assert.equal(programForm(true, ""), "start");
  assert.equal(programForm(true, "localhost:9000"), "start");
});

test("criterion 4: the close check finds the followed local connector that runs a job", () => {
  const store = createLinkStore({ invoke: async () => ({ kind: "none" }) as never, listen: async () => () => undefined });
  const status = (name: string) => ({ type: "Status" as const, state: { name } as never, job: null, position: null, alarm: null });
  const find = () => store.localJob(isThisComputer, jobRuns);
  assert.equal(find(), null, "nothing followed");
  const release = store.acquire("p1", "127.0.0.1:7447", false);
  store.setStatus("p1", status("Idle"));
  assert.equal(find(), null, "idle");
  store.setStatus("p1", status("Running"));
  assert.deepEqual(find(), { profileId: "p1", address: "127.0.0.1:7447" });
  for (const name of ["Paused", "Homing", "Framing"]) {
    store.setStatus("p1", status(name));
    assert.notEqual(find(), null, name);
  }
  store.setStatus("p1", status("Ready"));
  assert.equal(find(), null, "a job that waits for its start asks nothing");
  release();
  store.setStatus("p1", status("Running"));
  assert.equal(find(), null, "not followed any more: no readable status, no ask");
  const other = createLinkStore({ invoke: async () => ({ kind: "none" }) as never, listen: async () => () => undefined });
  const away = other.acquire("p2", "laser.local:7447", false);
  other.setStatus("p2", status("Running"));
  assert.equal(other.localJob(isThisComputer, jobRuns), null, "a connector on another computer");
  away();
});
