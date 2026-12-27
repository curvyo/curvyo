// `specs/yccg-cloud` ux-notes 22.6 end words (criterion 119; debt "end words", UX review S6): the
// footer's state line of an ended job. The words of a stop come from Rust (`stopped_by`), passed
// in because `connectorText.ts` loads without wasm; `curvyo-ui-core` tests the words themselves.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type JobState, type StatusMessage, jobStateLine } from "../src/lib/connectorText.ts";

const status = (state: JobState, line: number, lines: number, over: Partial<StatusMessage> = {}): StatusMessage => ({
  type: "Status",
  state,
  job: { job_id: "x", line, lines, elapsed_ms: 0 },
  position: null,
  alarm: null,
  ...over,
});
const calls: [number, string][] = [];
const stoppedText = (line: number, by: string): string => {
  calls.push([line, by]);
  return `<stopped ${line} ${by}>`;
};

test("S6 end word: Stop by a client carries the stopper's name from Status.stopped_by", () => {
  calls.length = 0;
  const done: JobState = { name: "Done", result: "Stopped" };
  const line = jobStateLine(status(done, 9, 40, { stopped_by: "curvyoctl on Laser PC" }), null, null, "lines", stoppedText);
  assert.equal(line?.text, "<stopped 9 curvyoctl on Laser PC>");
  assert.deepEqual(calls, [[9, "curvyoctl on Laser PC"]]);
});

test("S6 end word: Stop with no stopper named asks for the plain 'Stopped at line' text", () => {
  calls.length = 0;
  const done: JobState = { name: "Done", result: "Stopped" };
  jobStateLine(status(done, 9, 40), null, null, "lines", stoppedText);
  assert.deepEqual(calls, [[9, ""]]);
  assert.equal(jobStateLine(status(done, 9, 40), null)?.text, "Stopped at line 9");
});

test("S6 end word: the program's end, a failure and an alarm keep their words", () => {
  assert.equal(jobStateLine(status({ name: "Done", result: "Completed" }, 5000, 5000), null)?.text, "Completed, 5,000 lines");
  assert.equal(jobStateLine(status({ name: "Done", result: "Failed" }, 4, 9), null)?.text, "Failed at line 4");
  assert.equal(jobStateLine(status({ name: "Alarm" }, 4, 9, { alarm: "Hard limit" }), null)?.text, "Alarm: Hard limit");
});

test("S3j-C12 end word: a Stop before the first line ran says Stopped, with no line 0", () => {
  const done: JobState = { name: "Done", result: "Stopped" };
  calls.length = 0;
  assert.equal(jobStateLine(status(done, 0, 40), null, null, "lines", stoppedText)?.text, "Stopped");
  assert.equal(jobStateLine(status(done, 0, 40), null)?.text, "Stopped");
  assert.equal(
    jobStateLine(status(done, 0, 40, { stopped_by: "Laptop" }), null, null, "lines", stoppedText)?.text,
    "Stopped by Laptop",
  );
  assert.deepEqual(calls, []);
});
