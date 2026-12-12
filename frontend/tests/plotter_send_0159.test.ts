// `specs/0159-cutting-plotter` slice 9 (criteria 94, 96 to 99; UX notes 25.4): the footer of a
// plotter page counts HPGL and GP-GL progress in commands, names the cutter's stop and its
// not-ready word, and Send to machine hands the page's dialect and mode to the host.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type LinkHost, createLinkStore } from "../src/lib/connectorLink.ts";
import {
  type ControllerInfo,
  type JobState,
  type StatusMessage,
  CUTTER_STOPPED_TEXT,
  countUnit,
  jobStateLine,
} from "../src/lib/connectorText.ts";
import { controlsLine } from "../src/lib/machineControls.ts";

const JOB = "11111111-1111-4111-8111-111111111111";

const status = (state: JobState, detail: string | null = null): StatusMessage => ({
  type: "Status",
  state,
  job: { job_id: JOB, line: 420, lines: 12_000, elapsed_ms: 0 },
  position: null,
  alarm: null,
  ...(detail === null ? {} : { detail }),
});

const info = (dialect: ControllerInfo["dialect"], mode: ControllerInfo["mode"] = null): ControllerInfo => ({
  name: "Cutter",
  firmware: "",
  dialect,
  mode,
});

test("c94: HPGL and GP-GL count commands, G-code lines", () => {
  assert.equal(countUnit(info("hpgl")), "commands");
  assert.equal(countUnit(info("gpgl")), "commands");
  assert.equal(countUnit(info("gcode", "spindle")), "lines", "CutcutGo counts lines (C43)");
  assert.equal(countUnit(null), "lines");
  const done = status({ name: "Done", result: "Completed" });
  assert.equal(jobStateLine(done, null, null, "commands")?.text, "Completed, 12,000 commands");
  assert.equal(jobStateLine(done, null)?.text, "Completed, 12,000 lines");
});

test("c97: a stopped cutter job says the cutter finishes what it received", () => {
  const stopped = status({ name: "Done", result: "Stopped" });
  assert.deepEqual(jobStateLine(stopped, null, null, "commands"), { text: CUTTER_STOPPED_TEXT, failure: false });
  assert.equal(CUTTER_STOPPED_TEXT, "Stopped. The cutter finishes what it has already received.");
  assert.equal(jobStateLine(stopped, null)?.text, "Stopped at line 420");
});

test("c98: a GP-GL cutter that is not ready names its word in the state line", () => {
  const held = status({ name: "Running" }, "Controller state: Cutter not ready: unloaded.");
  assert.deepEqual(jobStateLine(held, null, null, "commands"), { text: "Cutter not ready: unloaded.", failure: false });
  assert.equal(jobStateLine(status({ name: "Running" }), null, null, "commands")?.text, "Running");
});

test("c100: a lost cutter fails the job with its cause", () => {
  const lost = status({ name: "Done", result: "Failed" }, "Cutter disconnected");
  assert.deepEqual(jobStateLine(lost, null, null, "commands"), { text: "Cutter disconnected", failure: true });
});

test("c99: the footer's state line takes the unit of the connector's controller", () => {
  const host: LinkHost = { invoke: async () => undefined as never, listen: async () => () => undefined };
  const entry = { ...createLinkStore(host).get("x"), controller: info("hpgl") };
  const line = controlsLine({ ...entry, status: status({ name: "Done", result: "Completed" }) });
  assert.equal(line?.text, "Completed, 12,000 commands");
});

test("c96: Send hands the page's dialect and mode to the host", async () => {
  const calls: Record<string, unknown>[] = [];
  const host: LinkHost = {
    invoke: async (command: string, args?: Record<string, unknown>) => {
      if (command === "connector_send_page_job" && args) calls.push(args);
      return { kind: "failed", error: { kind: "timedOut" } } as never;
    },
    listen: async () => () => undefined,
  };
  const store = createLinkStore(host);
  const bytes = new TextEncoder().encode("IN;PU0,0;\n");
  await store.sendPage("p", "cutter.local", { token: 1, name: "Cut", bytes, dialect: "hpgl", mode: null }, () => undefined);
  await store.sendPage("p", "cutter.local", { token: 2, name: "Cut", bytes, dialect: "gcode", mode: "spindle" }, () => undefined);
  await store.sendPage("p", "cutter.local", { token: 3, name: "Laser", bytes, dialect: "gcode", mode: "laser" }, () => undefined);
  assert.deepEqual(
    calls.map((c) => [c.dialect, c.mode]),
    [
      ["hpgl", null],
      ["gcode", "spindle"],
      ["gcode", "laser"],
    ],
  );
});

test("zxzg 34: Send hands the plotter step to the host for the connector's cut meter", async () => {
  const calls: Record<string, unknown>[] = [];
  const host: LinkHost = {
    invoke: async (command: string, args?: Record<string, unknown>) => {
      if (command === "connector_send_page_job" && args) calls.push(args);
      return { kind: "failed", error: { kind: "timedOut" } } as never;
    },
    listen: async () => () => undefined,
  };
  const store = createLinkStore(host);
  const bytes = new TextEncoder().encode("M0,0\u0003");
  await store.sendPage("p", "cutter.local", { token: 1, name: "Cut", bytes, dialect: "gpgl", mode: null, stepUm: 50 }, () => undefined);
  await store.sendPage("p", "cutter.local", { token: 2, name: "Laser", bytes, dialect: "gcode", mode: "laser" }, () => undefined);
  assert.deepEqual(
    calls.map((c) => c.stepUm),
    [50, null],
  );
});
