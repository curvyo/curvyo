// Independent acceptance tests for `specs/x0k2-continue-job` slice 1, criteria 2, 4 and 10, written
// from the specification before reading the implementation. Only the pure text and entry helpers
// are reached here; the rendering of the bar, the toggle and the greyed states needs a browser
// and is not covered by this file.
import assert from "node:assert/strict";
import { test } from "node:test";

import { entryLine, entryName, earlierCause, hasMap, laterCause } from "../src/lib/continueJob.ts";
import type { ListEntry } from "../src/lib/jobList.ts";

function point(line: number, extra: Record<string, unknown> = {}) {
  return { line, at: [line - 1, 5], ...extra };
}

function row(points: unknown[], extra: Record<string, unknown> = {}): ListEntry {
  return {
    job_id: "00000000-0000-0000-0000-000000000009",
    name: "pocket.gcode",
    lines: 67,
    bytes: 951,
    sent_by: "Phone",
    position: 0,
    run_next: false,
    interrupted_at: 43,
    restart_line: 24,
    line_approximate: false,
    entry_points: points,
    ...extra,
  } as unknown as ListEntry;
}

// Criterion 2: the bar names the entry as the pass and its line.
test("x0k2_c02_the_bar_names_a_pass_entry_as_pass_k_of_n_and_operation", () => {
  const r = row([point(24, { operation: "Pocket 2", pass: 3, passes: 5 })]);
  assert.equal(entryName(r, 0), "Pass 3 of 5, Pocket 2");
  assert.equal(entryLine(r, 0), 24);
});

// Criterion 2 and 10: without a job map the bar shows the line of the total and no pass name.
test("x0k2_c02_x0k2_c10_without_a_map_the_bar_shows_line_n_of_total_and_no_pass", () => {
  const r = row([point(28)], { restart_line: 28 });
  const name = entryName(r, 0);
  assert.match(name, /Line 28 of 67/);
  assert.doesNotMatch(name, /Pass/);
  assert.equal(hasMap(r), false);
});

// Criterion 4: Later is disabled at the proposed entry with its words; Earlier at the first
// released point is disabled with "At the start of the job".
test("x0k2_c04_later_is_disabled_at_the_proposal_and_earlier_at_the_first_point", () => {
  const r = row([point(24, { operation: "Pocket 2", pass: 3, passes: 4 }), point(18), point(8)]);
  assert.equal(laterCause(0), "At the proposed entry");
  assert.equal(laterCause(1), null, "Later is enabled after an Earlier step");
  assert.equal(earlierCause(r, 0), null, "Earlier is enabled at the proposal");
  assert.equal(earlierCause(r, 2), "At the start of the job", "at the first released point");
});

// Criterion 10: a job without a map has one entry, and Earlier and Later are absent (the flow
// offers no step for them); the row is not refused for the missing map.
test("x0k2_c10_a_job_without_a_map_has_one_entry_and_no_earlier_step", () => {
  const r = row([point(28)], { restart_line: 28 });
  assert.equal(r.entry_points.length, 1);
  assert.equal(hasMap(r), false);
  assert.equal(entryLine(r, 0), 28, "the proposal is today's line");
});
