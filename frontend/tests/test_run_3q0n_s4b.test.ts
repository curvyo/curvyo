// `specs/3q0n-machine-setup-and-jog` slice 4b: the Test runs step as far as the shell decides it:
// the decoders of the session's view and actions, the words, and the wiring a source check can see
// (the footer Stop, the focus rule, the host calls, no success notice). The rules (levels, Return
// check, Stop and restore, legs) are Rust's and tested there; nothing here waits.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { STEPS, STEP_TITLES, stepFooter } from "../src/lib/machineSetupView.ts";
import { CAP_WORDS, decodeActions, decodeLegs, decodeTestRun, runFooter } from "../src/lib/machineTestRunView.ts";

const source = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");

const view = (extra: Record<string, unknown> = {}) =>
  JSON.stringify({
    available: true,
    mill: true,
    z: false,
    size: "50",
    size_error: null,
    size_note: null,
    lines: [],
    phase: "setup",
    level: { n: 1, of: 8, rate: "500 mm/min", accel: "20 mm/s²", measure: "50 mm in 6.0 s" },
    ladder: [],
    run: { enabled: true, cause: null, busy: false },
    answering: false,
    returned: null,
    faster: { enabled: false, cause: "Not answered yet", busy: false },
    keep_label: "Keep 500",
    keep: false,
    slower: false,
    again: false,
    at_cap: false,
    show_in_settings: false,
    restore: { enabled: false, cause: null, busy: false },
    dont_know: true,
    stop: false,
    failure: null,
    summary: null,
    directions: { x: null, y: null, row: null, cause: null, show: null },
    ...extra,
  });

test("S4b-C4: step 5 is Test runs and the footer reads Step 5 of 5, with the level while it runs", () => {
  assert.equal(STEPS[4], "test");
  assert.equal(STEP_TITLES.test, "Test runs");
  assert.equal(stepFooter(4), "Step 5 of 5");
  assert.equal(runFooter(stepFooter(4), decodeTestRun(view())), "Step 5 of 5");
  const running = decodeTestRun(view({ phase: "moving", level: { n: 2, of: 8, rate: "", accel: "", measure: "" } }));
  assert.equal(runFooter(stepFooter(4), running), "Step 5 of 5 · Running level 2");
});

test("S4b-C5: a member's view is not available and decodes to nothing", () => {
  assert.equal(decodeTestRun('{"available":false}'), null);
  assert.equal(decodeTestRun("garbage"), null);
  assert.equal(decodeTestRun(view())?.mill, true);
});

test("S4b-C6, C9: the session's actions decode in order, anything else is no action", () => {
  const text = '{"actions":[{"do":"cancel"},{"do":"write","rows":[{"key":"$110"}]}]}';
  assert.deepEqual(decodeActions(text).map((a) => a.do), ["cancel", "write"]);
  assert.deepEqual(decodeActions("{}"), []);
  assert.deepEqual(decodeActions(undefined), []);
  assert.deepEqual(decodeActions("not json"), []);
});

test("S4b-C3, C4: the legs or the reason, never both", () => {
  assert.deepEqual(decodeLegs('{"legs":[{"x":1,"feed":600}]}'), { legs: [{ x: 1, feed: 600 }] });
  assert.deepEqual(decodeLegs('{"error":"There is no room for the pattern from here"}'), { error: "There is no room for the pattern from here" });
  assert.deepEqual(decodeLegs(undefined), { error: "Not available" });
});

test("S4b-C1: at the cap the words are the spec's", () => {
  assert.equal(CAP_WORDS, "That is the highest the assistant goes");
  const step = source("components/machinePane/TestRunStep.tsx");
  assert.match(step, /CAP_WORDS/);
  assert.match(step, /Show in Settings/);
});

test("S4b-C8: Not sure offers Run again and Keep, never Faster; No acts at once", () => {
  const step = source("components/machinePane/TestRunStep.tsx");
  // Faster is drawn only after Yes; the Not sure branch has Run again and Keep.
  assert.match(step, /view\.returned === "yes" \?[\s\S]{0,600}Faster/);
  assert.match(step, /Run again/);
  assert.match(step, /event: "return", answer: a\.id/);
});

test("S4b-C9: Stop is the Set up footer's button, enabled while the run is on or the head jogs", () => {
  const tab = source("components/machinePane/SetupTab.tsx");
  assert.match(tab, /STEPS\[step\] === "test"/);
  assert.match(tab, /Nothing to stop/);
  assert.match(tab, /testRun\.stop\(\)/);
  const hook = source("hooks/useTestRun.ts");
  // The pane losing the focus ends the run; a press inside it does not.
  assert.match(hook, /event: "focus_lost"/);
  assert.match(hook, /getElementById\("machine-pane"\)/);
  assert.match(hook, /jogRef\.current\.release\(\)/);
});

test("S4b-C6, C10: a level is the settings Write, the pattern is the path hold, nothing writes by itself", () => {
  const hook = source("hooks/useTestRun.ts");
  assert.match(hook, /connector_write_settings/);
  assert.match(hook, /connector_path_hold/);
  // No timer sends a write; only the session's actions do.
  assert.doesNotMatch(hook, /setTimeout\([^)]*connector_write_settings/);
  const step = source("components/machinePane/TestRunStep.tsx");
  assert.match(step, /Restore previous values/);
});

test("S4b-C11: Check X and Check Y jog 5 mm, a No is a changed row shown in Settings, nothing is written", () => {
  const hook = source("hooks/useTestRun.ts");
  assert.match(hook, /const CHECK_MM = "5"/);
  const step = source("components/machinePane/TestRunStep.tsx");
  assert.match(step, /Check \$\{axis\}/);
  assert.match(step, /Did the \$\{tool\} move to the right\?/);
  assert.match(step, /Did the \$\{tool\} move away from you\?/);
  assert.doesNotMatch(step, /connector_write_settings/);
});

test("No hint labels and no success notice: the step draws failures only", () => {
  const step = source("components/machinePane/TestRunStep.tsx");
  assert.doesNotMatch(step, /<Notice|toast/i);
  assert.match(step, /AlertLine/);
});
