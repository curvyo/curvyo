// `specs/x0k2-continue-job` criterion 24 (ux-notes 3): the presses from the Continue job press up to and
// including the press that starts the machine, counted by pressing what the bar's own step functions say
// is open until Start's cause is null. Nothing here knows a count in advance; the expected numbers are
// the table of ux-notes 3. The rows are the shape of the connector's `JobList` (hand-made, not dumped
// from the virtual GRBL cases: plan.md "Slice 5: decisions and what is open").
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";
import { createDragControl } from "../src/lib/continueDrag.ts";
import { chosenPoint, entryLine } from "../src/lib/continueJob.ts";
import { type StartFlow, startCause, workpieceState } from "../src/lib/continueStart.ts";
import {
  NO_TOOL,
  type ToolRun,
  type ToolScenario,
  begin,
  confirmed,
  measuring,
  scenarioFor,
  toolRows,
  toolStartCause,
  toolStep,
  touched,
} from "../src/lib/continueTool.ts";
import { NO_WORKPIECE, confirmGiven, headOnIndex, referenceConfirm, secondConfirm, setUpConfirm, workpieceStep } from "../src/lib/continueWorkpiece.ts";
import { type ListEntry } from "../src/lib/jobList.ts";
import { POSITION_UNKNOWN, machineStep } from "../src/lib/machineControls.ts";

const POINTS = [
  { line: 1234, at: [100, 100] as [number, number], operation: "Pocket", pass: 3, passes: 3 },
  { line: 900, at: [80, 100] as [number, number], operation: "Pocket", pass: 2, passes: 3 },
  { line: 600, at: [60, 100] as [number, number], operation: "Pocket", pass: 1, passes: 3 },
  { line: 300, at: [20, 40] as [number, number], operation: "Profile", pass: 1, passes: 1 },
];

const row = (over: Partial<ListEntry> = {}): ListEntry => ({
  job_id: "sign",
  name: "sign.gcode",
  lines: 4000,
  bytes: 4301,
  sent_by: "Phone",
  position: 0,
  interrupted_at: 1249,
  restart_line: 1234,
  ...over,
});
// The mill's row is the connector's own golden message (`curvyo-connector-core/tests/fixtures/messages`), the
// message the connector's tests produce for a row with entry points (adrs X18, dated amendment 2026-12-23).
const GOLDEN = (JSON.parse(readFileSync(new URL("../../curvyo-connector-core/tests/fixtures/messages/job_list_continue_points.json", import.meta.url), "utf8")) as { waiting: ListEntry[] }).waiting[0];
const MILL = row({ ...GOLDEN, name: "sign.gcode", lines: 4000, bytes: 4301, interrupted_at: 1249 });
const LASER = row({ reference: [12, 40], run_offset: [0, 0] });

const idle = (extra: object = {}, homing = true) =>
  ({
    ...createLinkStore({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => {}) }).get("p"),
    controller: { settings: { homing } },
    status: { type: "Status", state: { name: "Idle" }, job: null, alarm: null, position: null, machine_position: [5, 6, 7], work_offset: [10, 20, -3], homed: true, ...extra },
  }) as never;

interface Case {
  mill: boolean;
  row: ListEntry;
  /** The owner presses Workpiece moved (a laser's step opens on his word). */
  moved?: boolean;
  /** The owner presses New tool for a job that stopped with the same tool, or Measure for a sensor job. */
  newTool?: ToolScenario;
  /** Earlier presses. */
  earlier?: number;
  /** The controller has no homing (`$22=0`). */
  noHome?: boolean;
}

/** Presses until Start's cause is null; the names are what the bar's buttons say. */
function walk(c: Case): string[] {
  let current = c.row;
  const entry = idle({}, c.noHome !== true);
  const flow: StartFlow = { mill: c.mill, workpiece: NO_WORKPIECE, tool: NO_TOOL };
  const log = ["Continue job"];
  if (c.moved === true) {
    flow.workpiece = { ...flow.workpiece, moved: true };
    log.push("Workpiece moved");
  }
  if (c.newTool !== undefined) {
    flow.tool = begin(scenarioFor(current, c.newTool));
    log.push("New tool");
  }
  for (let i = 0; i < (c.earlier ?? 0); i += 1) log.push("Earlier");
  for (let guard = 0; guard < 30; guard += 1) {
    if (startCause(entry, current, flow) === null) break;
    const machine = machineStep(entry, current, c.mill, confirmGiven(flow.workpiece.confirm));
    // "Position unknown" has no control: the Workpiece step below proves it.
    if (machine !== null && machine !== POSITION_UNKNOWN) {
      // Home: the connector drops its cause once the machine is homed again.
      log.push("Home");
      current = { ...current, restart_cause: null };
      continue;
    }
    if (toolStartCause(current, c.mill, flow.tool) !== null) {
      const step = toolStep(current, c.mill, flow.tool);
      if (step === null) throw new Error("no tool step");
      if (!flow.tool.pressed) {
        flow.tool = begin(scenarioFor(current, "sensor"));
        log.push(step.button ?? "New tool");
        continue;
      }
      const rows = toolRows(flow.tool.scenario);
      const at = rows[step.current];
      if (at.button === "Confirm") flow.tool = confirmed(flow.tool, at.row);
      else {
        // Measure does the work: the rows after it that are Automatic are done by the probe.
        let next = step.current + 1;
        while (next < rows.length && rows[next].chip === "Automatic") next += 1;
        flow.tool = touched(measuring(flow.tool), next - step.current);
      }
      log.push(at.label);
      continue;
    }
    const wp = workpieceStep(current, c.mill, workpieceState(current, flow));
    if (wp !== null && wp.state === "open" && headOnIndex(wp) !== null) {
      // Two points (the job's own marks or the owner's): one press per point, the head standing on each.
      // The operator jogs the head onto each of the row's points before the press.
      const at = (i: number) => idle({ machine_position: [...(current.references?.[i] ?? [0, 0]), 7] }).status;
      const first = flow.workpiece.confirm.at === null ? referenceConfirm(at(0), true) : flow.workpiece.confirm;
      const next = first !== null && headOnIndex(wp) === 2 ? secondConfirm(first, at(1)) : first;
      flow.workpiece = { ...flow.workpiece, confirm: next ?? flow.workpiece.confirm };
      log.push(`Reference ${headOnIndex(wp)} confirm`);
      continue;
    }
    if (wp !== null && wp.state === "open") {
      const confirm = c.mill ? setUpConfirm(entry.status) : referenceConfirm(entry.status);
      flow.workpiece = { ...flow.workpiece, confirm: confirm ?? flow.workpiece.confirm };
      log.push(c.mill ? "Workpiece is set up" : "Head is on the point");
      continue;
    }
    throw new Error(`stuck on "${startCause(entry, current, flow)}" after ${log.join(", ")}`);
  }
  assert.equal(startCause(entry, current, flow), null, `Start waits: ${log.join(", ")}`);
  log.push("Continue from line");
  return log;
}

test("criterion 24: stop with nothing changed is 2 presses, laser and mill", () => {
  assert.deepEqual(walk({ mill: false, row: LASER }), ["Continue job", "Continue from line"]);
  assert.deepEqual(walk({ mill: true, row: MILL }), ["Continue job", "Continue from line"]);
});

test("criterion 24: after a reset that needs Home, one more press, laser and mill", () => {
  assert.equal(walk({ mill: false, row: { ...LASER, restart_cause: "Not homed" } }).length, 3);
  const mill = walk({ mill: true, row: { ...MILL, restart_cause: "Not homed" } });
  assert.deepEqual(mill, ["Continue job", "Home", "Continue from line"]);
});

test("criterion 24: without limit switches a reset is 3 presses on a laser: the confirm is the position, no Home", () => {
  const log = walk({ mill: false, row: { ...LASER, restart_cause: POSITION_UNKNOWN }, noHome: true });
  assert.deepEqual(log, ["Continue job", "Head is on the point", "Continue from line"]);
  assert.equal(walk({ mill: false, row: LASER, noHome: true }).length, 2, "after a Stop with the position unchanged: 2");
});

test("criterion 24: a moved workpiece is 4 on a laser (the reference confirm) and 3 on a mill whose offset changed", () => {
  assert.deepEqual(walk({ mill: false, row: LASER, moved: true }), ["Continue job", "Workpiece moved", "Head is on the point", "Continue from line"]);
  const changed = { ...MILL, offset_change: [{ axis: "X" as const, old: 10, new: 12.5 }] };
  assert.deepEqual(walk({ mill: true, row: changed }), ["Continue job", "Workpiece is set up", "Continue from line"]);
});

test("criterion 24: a new tool is 4 presses for scenario A (Z is set) and C (Measure), 7 for the plate", () => {
  assert.deepEqual(walk({ mill: true, row: MILL, newTool: "manual" }), ["Continue job", "New tool", "Z is set", "Continue from line"]);
  assert.deepEqual(walk({ mill: true, row: MILL, newTool: "sensor" }), ["Continue job", "New tool", "Measure the tool", "Continue from line"]);
  const plate = walk({ mill: true, row: MILL, newTool: "plate" });
  assert.equal(plate.length, 7, plate.join(", "));
  assert.deepEqual(plate.slice(0, 3), ["Continue job", "New tool", "Probe clip is on the tool"]);
});

test("criterion 24: each Earlier is one more press", () => {
  assert.equal(walk({ mill: true, row: MILL, earlier: 2 }).length, 4);
  assert.equal(walk({ mill: true, row: { ...MILL, restart_cause: "Not homed" }, earlier: 1 }).length, 4);
});

test("criterion 23, 24: a drag is one press however far it goes, and lands where as many Earlier presses would", () => {
  const control = createDragControl();
  let back = 0;
  const placed = MILL.entry_points!.map((p) => p.at);
  control.bind({ enabled: () => true, ringScreen: () => [300, 200], placed: () => placed, back: () => back, setBack: (b) => (back = b) });
  // One press on the ring, one move to the third point's place (the golden row's third point), one release: a single gesture.
  assert.equal(control.down([300, 200], [12.5, 30]), true);
  control.move([0, 0]);
  control.up();
  assert.equal(back, 2);
  const byEarlier = walk({ mill: true, row: MILL, earlier: 2 });
  assert.equal(byEarlier.filter((p) => p === "Earlier").length, back, "the same entry takes as many Earlier presses");
  assert.equal(chosenPoint(MILL, back)?.line, 40);
  assert.equal(entryLine(MILL, back), 40);
});

test("criterion 38: a moved workpiece with two points is 5 presses, the job's marks or the owner's", () => {
  // The two points of the job's marks, in machine XY with the run's work offset at 0, 0.
  const pair = row({ reference: [12, 40], run_offset: [0, 0], references: [[12, 40], [112, 40]] });
  assert.deepEqual(walk({ mill: false, row: pair, moved: true }), [
    "Continue job",
    "Workpiece moved",
    "Reference 1 confirm",
    "Reference 2 confirm",
    "Continue from line",
  ]);
  assert.equal(walk({ mill: false, row: pair }).length, 2, "a stop with the workpiece in place stays 2");
});

test("criterion 40: a mill whose job cut its two spots, workpiece moved, is 5 presses like a laser's pair", () => {
  const pair = row({ run_offset: [0, 0], references: [[-120, -100], [-40, -100]] });
  assert.deepEqual(walk({ mill: true, row: pair, moved: true }), [
    "Continue job",
    "Workpiece moved",
    "Reference 1 confirm",
    "Reference 2 confirm",
    "Continue from line",
  ]);
  assert.equal(walk({ mill: true, row: pair }).length, 2, "a stop with the workpiece in place stays 2");
});
