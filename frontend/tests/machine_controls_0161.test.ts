// `specs/0161-cnc-output` slice 8 (criteria 95 to 97, 99; UX notes 23): the CNC jog pad's Z column,
// steps and roving, the enabling rules during a tool change's hold, its Paused line, the
// position readout, and the footer's control set from the output group.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { type LinkHost, type LinkEntry, createLinkStore } from "../src/lib/connectorLink.ts";
import { type JobState, type StatusMessage } from "../src/lib/connectorText.ts";
import {
  CNC_STEPS,
  STEPS,
  padFocusAfter,
  padRequest,
  readJogView,
  stepsOf,
  writeJogView,
} from "../src/lib/jog.ts";
import { homeButton, inToolChange, jogCause, positionReadout, toolChangeLine } from "../src/lib/machineControls.ts";
import { decodeOutputGroup } from "../src/lib/outputView.ts";

const JOB = "11111111-1111-4111-8111-111111111111";
const status = (state: JobState, extra: Partial<StatusMessage> = {}): StatusMessage => ({
  type: "Status",
  state,
  job: null,
  position: null,
  alarm: null,
  ...extra,
});
const host = (): LinkHost => ({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => undefined) });
const entry = (s: StatusMessage | null): LinkEntry => ({ ...createLinkStore(host()).get("x"), link: "paired", status: s });
const job = (line: number) => ({ job_id: JOB, line, lines: 148, elapsed_ms: 1000 });

test("c96 the CNC pad steps 0.01 to 10 mm and keeps its step apart from the laser's", () => {
  assert.deepEqual([...CNC_STEPS], ["0.01", "0.1", "1", "10"]);
  assert.deepEqual(stepsOf("full"), STEPS);
  const kept = new Map<string, string>();
  const storage = { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) };
  writeJogView(storage, { open: true, step: "0.01" }, "cnc");
  assert.deepEqual(readJogView(storage, "cnc"), { open: true, step: "0.01" });
  assert.deepEqual(readJogView(storage, "full"), { open: false, step: "1" }, "the laser's step does not change");
  writeJogView(storage, { open: true, step: "50" }, "full");
  kept.set("curvyo.jogPad.cnc", JSON.stringify({ open: true, step: "50" }));
  assert.equal(readJogView(storage, "cnc").step, "1", "50 mm is no CNC step");
});

test("c96 Z+ and Z- jog the Z axis and join the arrows' roving", () => {
  assert.deepEqual(padRequest("bottom_left", "zminus", "0.1"), { axis: "Z", direction: "Minus", step: "0.1" });
  assert.deepEqual(padRequest("top_right", "zplus", "10"), { axis: "Z", direction: "Plus", step: "10" });
  assert.deepEqual(padRequest("bottom_left", "right", "1"), { axis: "X", direction: "Plus", step: "1" });
  assert.equal(padFocusAfter("right", "ArrowRight"), "zplus");
  assert.equal(padFocusAfter("zplus", "ArrowDown"), "zminus");
  assert.equal(padFocusAfter("zminus", "ArrowUp"), "zplus");
  assert.equal(padFocusAfter("zminus", "ArrowLeft"), "right");
  assert.equal(padFocusAfter("zplus", "ArrowUp"), null);
  assert.equal(padFocusAfter("up", "ArrowDown"), "down");
});

test("c99 the hold at a tool change enables the pad, Zero and Home; a plain pause does not", () => {
  const hold = status({ name: "Paused" }, { job: job(40), tool_change: "Tool change: T2 Flat 3.175 mm" });
  assert.equal(inToolChange(hold), true);
  assert.equal(jogCause(entry(hold), false), null);
  assert.equal(homeButton(entry(hold)).enabled, true);
  assert.equal(toolChangeLine(hold), "Paused at line 41: Tool change: T2 Flat 3.175 mm");
  const pause = status({ name: "Paused" }, { job: job(40) });
  assert.equal(jogCause(entry(pause), false), "A job is running");
  assert.equal(homeButton(entry(pause)).cause, "A job is running");
  assert.equal(toolChangeLine(pause), null);
  assert.equal(jogCause(entry(status({ name: "Running" }, { job: job(3) })), false), "A job is running");
});

test("c97 the readout shows the work position with Z", () => {
  assert.equal(positionReadout(status({ name: "Idle" }, { position: [10, 0.001, -2] })), "X 10.00 Y 0.00 Z −2.00");
  assert.equal(positionReadout(status({ name: "Idle" })), null);
});

test("c95 the output group names the footer's control set", () => {
  const fixture = new URL("../../curvyo-editor-wasm/tests/fixtures/output_view/start_home_then_origin.json", import.meta.url);
  const base = (JSON.parse(readFileSync(fixture, "utf8")) as { output: Record<string, unknown> }).output;
  assert.equal(decodeOutputGroup(base)?.controls, "full", "a laser page's full set");
  assert.equal(decodeOutputGroup({ ...base, controls: "cnc" })?.controls, "cnc");
  assert.equal(decodeOutputGroup({ ...base, controls: "job" })?.controls, "job");
  assert.equal(decodeOutputGroup({ ...base, controls: undefined }), null, "a missing set is refused");
});
