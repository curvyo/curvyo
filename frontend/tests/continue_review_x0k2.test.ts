// `specs/x0k2-continue-job` closing round (ux-notes X53 to X56; criteria 16, 30): the turn word as seen on the
// page, the turn alone without a zero shift, the small turn the connector decides, and the Continue bar's
// source rules (Earlier and Later while the entry waits, the Machine group without "Testing").
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { NO_WORKPIECE, type WorkpieceState, mapText, pageMirrored, pairMap, workpieceDescription, workpieceStep } from "../src/lib/continueWorkpiece.ts";
import { type ListEntry } from "../src/lib/jobList.ts";
import { middleCut, referenceCaption } from "../src/lib/jobReferences.ts";

const turnedRow = (degrees: number): ListEntry => {
  const r = (degrees * Math.PI) / 180;
  return {
    job_id: "sign",
    name: "sign.gcode",
    lines: 40,
    bytes: 400,
    sent_by: "Phone",
    position: 0,
    interrupted_at: 30,
    restart_line: 28,
    reference: [12, 40],
    run_offset: [0, 0],
    turn: { turn: { cos: Math.cos(r), sin: Math.sin(r) }, shift: [0, 0] },
  } as ListEntry;
};
const st = (over: Partial<WorkpieceState> = {}): WorkpieceState => ({ ...NO_WORKPIECE, ...over });

test("X56: the turn word is the one seen on the page: a mirrored machine frame reads it the other way", () => {
  assert.equal(pageMirrored("top_left", false), true);
  assert.equal(pageMirrored("bottom_right", false), true);
  assert.equal(pageMirrored("bottom_left", false), false);
  assert.equal(pageMirrored("top_right", false), false, "a half turn is no mirror");
  assert.equal(pageMirrored("top_left", true), false, "a CNC page is never turned round");
  const row = turnedRow(0.42);
  const mirrored = workpieceStep(row, false, st({ mirrored: true }));
  assert.match(workpieceDescription(mirrored!), /clockwise/);
  assert.doesNotMatch(workpieceDescription(mirrored!), /counter-clockwise/);
  const plain = workpieceStep(row, false, st());
  assert.match(workpieceDescription(plain!), /counter-clockwise/);
});

test("X55: a turn that left the midpoint where it was says the turn alone", () => {
  assert.equal(mapText([0, 0], 0.42), "Turned 0.42° counter-clockwise");
  assert.equal(mapText(null, -1.5), "Turned 1.50° clockwise");
  assert.equal(mapText([1, 2], 0.42), "Shift X 1.000, Y 2.000 mm, turned 0.42° counter-clockwise");
  assert.equal(mapText([0, 0], 0), null);
});

test("the preview shows the measured angle and leaves the decision on a small turn to the connector", () => {
  const map = pairMap(
    [[0, 0], [200, 0]],
    [[0, 0], [200 * Math.cos(0.00005), 200 * Math.sin(0.00005)]],
  );
  assert.ok("degrees" in map && map.degrees > 0);
});

test("the caption cuts a long name with the ellipsis character", () => {
  assert.equal(middleCut("a-very-long-name-for-a-job-file.gcode").length, 24);
  assert.match(referenceCaption({ ...turnedRow(0), name: "a-very-long-name-for-a-job-file.gcode" }), /…/);
});

test("criterion 16: the Entry group keeps Earlier and Later greyed while the entry waits, and the Machine group says no Testing", () => {
  const entry = readFileSync(new URL("../src/components/ContinueEntry.tsx", import.meta.url), "utf8");
  assert.match(entry, /waits \? STOPPED_AT_CHANGE : sending/);
  assert.match(entry, /mapped && !waits \? <span/, "the line stays hidden");
  const machine = readFileSync(new URL("../src/components/ContinueMachine.tsx", import.meta.url), "utf8");
  assert.doesNotMatch(machine, /Testing|Connection lost/);
  assert.match(machine, /greyed\("Home"/);
});
