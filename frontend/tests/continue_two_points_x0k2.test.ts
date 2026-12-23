// `specs/x0k2-continue-job` slice 6 (ux-notes 11, 18.1, 6; criteria 27 to 34): the two-point Workpiece step,
// the distance check, the guard on the latest confirm only, what a continue carries, the Job references
// rows and the head ring through the inverse map.
import assert from "node:assert/strict";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";
import { continueCall } from "../src/lib/continueJob.ts";
import {
  NO_CONFIRM,
  NO_WORKPIECE,
  type WorkpieceState,
  afterClear,
  clearedBy,
  confirmGiven,
  headOnIndex,
  isFailureWord,
  mapText,
  pairMap,
  referenceConfirm,
  secondConfirm,
  workpieceCause,
  workpieceDescription,
  workpieceFields,
  workpieceStep,
} from "../src/lib/continueWorkpiece.ts";
import { activeMap, pairTurn, throughInverse } from "../src/lib/headRing.ts";
import { type ListEntry } from "../src/lib/jobList.ts";
import { UNKNOWN_TYPE, middleCut, referenceCause, referenceCaption, referenceJob, referenceRows } from "../src/lib/jobReferences.ts";

const row = (over: Partial<ListEntry> = {}): ListEntry => ({
  job_id: "sign",
  name: "sign.gcode",
  lines: 4000,
  bytes: 4301,
  sent_by: "Phone",
  position: 0,
  interrupted_at: 1249,
  restart_line: 1234,
  reference: [12, 40],
  run_offset: [0, 0],
  references: [
    [20, 20],
    [120, 20],
  ],
  ...over,
});
const status = (name: string, extra: object = {}) => ({ type: "Status", state: { name }, job: null, position: null, alarm: null, ...extra }) as never;
const link = (s: unknown, extra: object = {}) =>
  ({
    ...createLinkStore({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => {}) }).get("p"),
    status: s,
    ...extra,
  }) as never;
const st = (over: Partial<WorkpieceState> = {}): WorkpieceState => ({ ...NO_WORKPIECE, ...over });
const head = (x: number, y: number) => status("Idle", { machine_position: [x, y, 0], work_offset: [0, 0, 0] });

test("criterion 28: the control reads Head is on 1, then Head is on 2 in place; markers 1 and 2 with the next one named", () => {
  const open = workpieceStep(row(), false, st({ moved: true }));
  assert.equal(open?.state, "open");
  assert.deepEqual(open?.references, [
    [20, 20],
    [120, 20],
  ]);
  assert.equal(open?.next, 0);
  assert.equal(headOnIndex(open), 1);
  const first = referenceConfirm(head(20, 20), true);
  assert.ok(first !== null);
  const half = workpieceStep(row(), false, st({ moved: true, confirm: first }));
  assert.equal(half?.word, "Reference 1 set");
  assert.equal(half?.next, 1);
  assert.equal(headOnIndex(half), 2);
  assert.equal(workpieceCause(half), "Reference 1 set");
  assert.equal(confirmGiven(first), false, "one of two confirms is not a confirm");
  assert.deepEqual(workpieceFields(first), {});
});

test("criterion 28: only the latest confirm is guarded, jogging from 1 to 2 clears nothing; the head leaving 2 clears 2 only", () => {
  const first = referenceConfirm(head(20, 20), true)!;
  assert.equal(clearedBy(first, head(70, 20)), null);
  const both = secondConfirm(first, head(120, 20))!;
  assert.equal(clearedBy(both, head(120, 20)), null);
  assert.equal(clearedBy(both, head(120.05, 20)), "Head moved from the reference point");
  assert.deepEqual(afterClear(both, "Head moved from the reference point"), { ...both, second: null });
  assert.equal(afterClear(both, "Work offset changed"), NO_CONFIRM);
  const offset = { ...both, seen: [0, 0, 0] as [number, number, number] };
  assert.equal(clearedBy(offset, status("Idle", { machine_position: [120, 20, 0], work_offset: [1, 0, 0] })), "Work offset changed");
  const cleared = workpieceStep(row(), false, st({ confirm: afterClear(both, "Head moved from the reference point"), cleared: "Head moved from the reference point" }));
  assert.equal(cleared?.word, "Head moved from the reference point");
  assert.equal(headOnIndex(cleared), 2);
});

test("criteria 29, 30: the distance check, the map in the head's terms and what the continue carries", () => {
  assert.deepEqual(pairMap([[20, 20], [120, 20]], [[20, 20], [120, 20]]), { degrees: 0, shift: [0, 0] });
  const far = pairMap([[20, 20], [120, 20]], [[0, 0], [101.2, 0]]);
  assert.deepEqual(far, { error: "The points are 1.20 mm further apart than the marks" });
  const near = pairMap([[20, 20], [120, 20]], [[0, 0], [98.8, 0]]);
  assert.deepEqual(near, { error: "The points are 1.20 mm closer together than the marks" });
  assert.ok("degrees" in pairMap([[20, 20], [120, 20]], [[0, 0], [100.4, 0]]));
  // A quarter turn counter-clockwise about the origin, then (200, -50).
  const now: [[number, number], [number, number]] = [[180, -30], [180, 70]];
  const map = pairMap([[20, 20], [120, 20]], now);
  assert.ok("degrees" in map && Math.abs(map.degrees - 90) < 1e-9);
  const first = referenceConfirm(head(180, -30), true)!;
  const both = secondConfirm(first, head(180, 70))!;
  const step = workpieceStep(row(), false, st({ confirm: both }));
  assert.equal(step?.state, "confirmed");
  assert.equal(step?.word, "Reference set");
  assert.equal(mapText(step?.shift ?? null, step?.degrees), `Shift X 110.000, Y 0.000 mm, turned 90.00° counter-clockwise`);
  assert.deepEqual(workpieceFields(both), {
    references: [
      [180, -30],
      [180, 70],
    ],
  });
  const call = continueCall(row({ entry_points: [{ line: 1234, at: [1, 2] }] }), 1234, { workpiece: st({ confirm: both }), measured: false });
  assert.deepEqual(call.kind === "continue" ? call.references : null, [
    [180, -30],
    [180, 70],
  ]);
  assert.match(workpieceDescription(step!), /turned 90\.00° counter-clockwise/);
});

test("criterion 29: a failed distance check is words, clears both confirms and the control is Head is on 1 again", () => {
  const failed = workpieceStep(row(), false, st({ cleared: "The points are 1.20 mm further apart than the marks" }));
  assert.equal(failed?.failed, true);
  assert.equal(headOnIndex(failed), 1);
  assert.equal(isFailureWord("Cannot turn line 1,234: G18"), true);
  assert.equal(isFailureWord("The turned job leaves the travel on X"), true);
  assert.equal(isFailureWord("Head moved from the reference point"), false);
  assert.equal(workpieceStep(row(), false, st({ cleared: "Cannot turn line 34: G18" }))?.failed, true);
});

test("criterion 33: a stored map shows as the done form with its turn and the entry applies it again", () => {
  const stored = row({ turn: { turn: { cos: 0, sin: 1 }, shift: [200, -50] } });
  const step = workpieceStep(stored, false, st());
  assert.equal(step?.state, "in_place");
  assert.equal(step?.degrees, 90);
  assert.match(workpieceDescription(step!), /turned 90\.00° counter-clockwise/);
});

test("criterion 34: one point on the entry keeps the one-point step", () => {
  const one = row({ references: [[20, 20], null] });
  const step = workpieceStep(one, false, st({ moved: true }));
  assert.equal(headOnIndex(step), null);
  assert.equal(step?.references?.length, 1);
  const confirm = referenceConfirm(head(11.5, 19.25))!;
  assert.deepEqual(workpieceFields(confirm), { references: [[11.5, 19.25]] });
});

test("criterion 27: the Job references rows, their words and what greys Set", () => {
  const job = row({ references: [[40, 60], null] });
  assert.deepEqual(referenceRows(job), [
    { index: 1, name: "Reference 1", coords: "X 40.000 Y 60.000" },
    { index: 2, name: "Reference 2", coords: null },
  ]);
  assert.equal(referenceCaption(job), "Job references · sign.gcode · machine coordinates");
  assert.equal(middleCut("a-very-long-name-for-a-job-file.gcode").length, 24);
  assert.equal(referenceCause(link(status("Idle", { machine_position: [1, 2, 0] }))), null);
  assert.equal(referenceCause(link(status("Running", { machine_position: [1, 2, 0] }))), "Machine is moving");
  assert.equal(referenceCause(link(status("Idle"))), "No position from the machine");
  assert.equal(referenceCause(link(status("Idle", { machine_position: [1, 2, 0] }), { lost: true })), "Connection lost");
  assert.equal(UNKNOWN_TYPE, "UnknownType");
  const list = { type: "JobList" as const, current: null, waiting: [row({ interrupted_at: null }), row({ job_id: "b", interrupted_at: null })] };
  assert.equal(referenceJob(link(status("Idle"), { jobList: list }))?.job_id, "sign");
  const held = { ...list, current: row({ job_id: "held", interrupted_at: null }) };
  assert.equal(referenceJob(link(status("Ready"), { jobList: held }))?.job_id, "held");
  assert.equal(referenceJob(link(status("Idle"), { jobList: held }))?.job_id, "sign");
  assert.equal(referenceJob(link(status("Idle"), { jobList: { ...list, waiting: [row()] } })), null, "an interrupted job has started");
});

test("X37: the head ring goes through the inverse of the map, so the dot reaches the entry ring", () => {
  const then: [[number, number], [number, number]] = [[20, 20], [120, 20]];
  const now: [[number, number], [number, number]] = [[180, -30], [180, 70]];
  const turn = pairTurn(then, now)!;
  assert.ok(Math.abs(turn.cos) < 1e-12 && Math.abs(turn.sin - 1) < 1e-12);
  // The map (x, y) -> (200 - y, x - 50): the head stands where the turned point (33, 43) went.
  const map = { ...turn, runOffset: [0, 0] as [number, number] };
  const at = throughInverse(head(200 - 43, 33 - 50), map)!;
  assert.ok(Math.abs(at.x - 33) < 1e-9 && Math.abs(at.y - 43) < 1e-9);
  // With a run offset the design place is the text's work place.
  const offset = throughInverse(head(200 - 43, 33 - 50), { ...map, runOffset: [3, -2] })!;
  assert.ok(Math.abs(offset.x - 30) < 1e-9 && Math.abs(offset.y - 45) < 1e-9);
  // A stored map of the running job.
  const running = row({ turn: { turn: { cos: 0, sin: 1 }, shift: [200, -50] }, references: undefined });
  const fromList = activeMap({ type: "JobList", current: running, waiting: [] }, null)!;
  assert.deepEqual([fromList.cos, fromList.sin, fromList.shift], [0, 1, [200, -50]]);
  assert.equal(activeMap({ type: "JobList", current: row(), waiting: [] }, null), null, "no map, the ring is placed as today");
  assert.equal(throughInverse(status("Idle"), map), null);
});
