// Independent acceptance tests for `specs/x0k2-continue-job` slice 6 on the app side (criteria 27 to
// 34 as the owner sees them; `ux-notes.md` 18.1 and 11), written from `specification.md` and the
// texts of the UX notes before reading the slice's frontend code. Pure functions only: the two
// points' map and its words, and the Job references rows.
import assert from "node:assert/strict";
import { test } from "node:test";

import { mapText, pairMap } from "../src/lib/continueWorkpiece.ts";
import { referenceRows } from "../src/lib/jobReferences.ts";

const THEN: [[number, number], [number, number]] = [
  [-100, -100],
  [-80, -100],
];

function assertNear(got: number, want: number, tolerance: number, what: string) {
  assert.ok(Math.abs(got - want) <= tolerance, `${what}: got ${got}, want ${want}`);
}

// ---------------------------------------------------------------------------------------------
// Criterion 29: the distance check with the spec's words, tolerance 0.5 mm.
// ---------------------------------------------------------------------------------------------

test("x0k2 s6 c29: 1.2 mm further apart than the marks gives the spec's words", () => {
  const map = pairMap(THEN, [
    [0, 0],
    [21.2, 0],
  ]);
  assert.deepEqual(map, { error: "The points are 1.20 mm further apart than the marks" });
});

test("x0k2 s6 c29: 1.2 mm closer together gives the spec's words", () => {
  const map = pairMap(THEN, [
    [0, 0],
    [18.8, 0],
  ]);
  assert.deepEqual(map, { error: "The points are 1.20 mm closer together than the marks" });
});

test("x0k2 s6 c29: 0.4 mm is within the match and gives a map", () => {
  const map = pairMap(THEN, [
    [0, 0],
    [20.4, 0],
  ]);
  assert.ok(!("error" in map), JSON.stringify(map));
});

test("x0k2 s6 c29: 0.6 mm is refused", () => {
  const map = pairMap(THEN, [
    [0, 0],
    [20.6, 0],
  ]);
  assert.ok("error" in map && map.error.includes("0.60 mm further apart"), JSON.stringify(map));
});

// ---------------------------------------------------------------------------------------------
// Criterion 30: the map the step shows is the turn in degrees and the shift of the midpoint.
// ---------------------------------------------------------------------------------------------

test("x0k2 s6 c30: a 90 degree turn is shown as 90 degrees with the midpoint shift", () => {
  const map = pairMap(THEN, [
    [0, 0],
    [0, 20],
  ]);
  assert.ok(!("error" in map), JSON.stringify(map));
  assertNear(map.degrees, 90, 1e-9, "turn");
  // The midpoints: then (-90, -100), now (0, 10).
  assertNear(map.shift[0], 90, 1e-9, "shift X");
  assertNear(map.shift[1], 110, 1e-9, "shift Y");
});

test("x0k2 s6 c31: a 150 degree turn is accepted (no limit on the angle)", () => {
  const map = pairMap(THEN, [
    [0, 0],
    [-17.320508075688772, 10],
  ]);
  assert.ok(!("error" in map), JSON.stringify(map));
  assertNear(map.degrees, 150, 1e-6, "turn");
});

// Changed in the closing round (architect should, 2026-12-24): the connector drops a small turn only when it moves
// every corner of the remainder's reach by 0.01 mm or less, so the preview shows the angle as measured.
test("x0k2 s6 c30: a turn that moves the farther point by 0.01 mm or less is shown as measured, the connector decides", () => {
  const eps = 0.001;
  const map = pairMap(THEN, [
    [0, 0],
    [20 * Math.cos(eps), 20 * Math.sin(eps)],
  ]);
  assert.ok(!("error" in map), JSON.stringify(map));
  assertNear(map.degrees, (eps * 180) / Math.PI, 1e-9, "the angle as measured");
});

test("x0k2 s6 c30: the words name the turn counter-clockwise with two decimals of a degree", () => {
  const text = mapText([1.24, -0.38], 0.42);
  assert.ok(text !== null, "a map has words");
  assert.ok(text.includes("turned 0.42°"), text);
  assert.ok(text.includes("counter-clockwise"), text);
  assert.ok(text.includes("1.240"), text);
});

// ---------------------------------------------------------------------------------------------
// Criterion 27 (the Jog tab's "Job references" rows, ux-notes 18.1): two rows named Reference 1
// and Reference 2, the stored coordinates in 3 decimals, "not set" muted when nothing is stored.
// ---------------------------------------------------------------------------------------------

function waitingRow(references: unknown) {
  return {
    job_id: "00000000-0000-0000-0000-000000000006",
    name: "sign.gcode",
    lines: 44,
    position: 1,
    interrupted_at: null,
    restart_line: null,
    restart_cause: null,
    entry_points: [],
    offset_change: [],
    reference: null,
    run_offset: null,
    turn: null,
    references,
  } as never;
}

test("x0k2 s6 c27: an unset pair shows Reference 1 and Reference 2 as not set", () => {
  // The row carries no coordinates for an unset point; the muted "not set" word is the view's.
  const rows = referenceRows(waitingRow([null, null]));
  assert.deepEqual(
    rows.map((r) => [r.name, r.coords]),
    [
      ["Reference 1", null],
      ["Reference 2", null],
    ],
  );
});

test("x0k2 s6 c27: a stored point shows its machine XY with three decimals", () => {
  const rows = referenceRows(
    waitingRow([
      [-100, -100],
      [-80, -100],
    ]),
  );
  const text = JSON.stringify(rows);
  assert.ok(text.includes("-100.000") || text.includes("−100.000"), text);
  assert.ok(text.includes("-80.000") || text.includes("−80.000"), text);
  assert.ok(!text.includes("null"), text);
});
