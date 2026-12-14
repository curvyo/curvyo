// `specs/3q0n-machine-setup-and-jog` slice 7 (S7-C11, C14, C15, C16, C19, C20): the guide's model
// from the connector's `Status.change`, and the component's rules read off its source. The row
// texts come from the editor's one string table; here a table of the same shape stands in.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import type { GuideView } from "../src/lib/connectorText.ts";
import { type RowText, guideHeading, guideRows, retryable, waitingForYou } from "../src/lib/toolChange.ts";

const SRC = path.resolve(import.meta.dirname, "..", "src");
const source = (rel: string) => readFileSync(path.join(SRC, rel), "utf8");

const YOU = ["spindle_off", "motors_held", "tool_in", "clip_on", "plate_in_place", "z_is_set", "measure", "clip_off", "release"];
const strings: RowText[] = [
  "stopped",
  "z_safe",
  "at_change_position",
  "probe_touched",
  "z_set",
  "length_stored",
  ...YOU,
].map((row) => ({ row, label: row.replaceAll("_", " "), chip: YOU.includes(row) ? "You" : "Automatic" }));

function view(rows: [string, GuideView["rows"][number]["state"]][], extra: Partial<GuideView> = {}): GuideView {
  return {
    change: 0,
    tool: 2,
    hold: 0,
    rows: rows.map(([row, state]) => ({ row, state })),
    offered: true,
    ready: false,
    ...extra,
  };
}

test("S7-C11: the first row that is not done is current, a You row carries Confirm", () => {
  const v = view([
    ["stopped", "done"],
    ["z_safe", "done"],
    ["spindle_off", "waiting"],
    ["tool_in", "waiting"],
    ["measure", "waiting"],
  ]);
  const rows = guideRows(v, strings, true);
  assert.deepEqual(
    rows.map((r) => [r.row, r.current, r.button]),
    [
      ["stopped", false, null],
      ["z_safe", false, null],
      ["spindle_off", true, "confirm"],
      ["tool_in", false, null],
      ["measure", false, null],
    ],
  );
  assert.equal(rows[2].chip, "You");
  assert.equal(rows[0].chip, "Automatic");
  assert.equal(waitingForYou(rows), "Waiting for you: spindle off");
});

test("S7-C16: Measure and Release are the buttons of the last row, never two release paths", () => {
  const measure = view([
    ["spindle_off", "confirmed"],
    ["measure", "waiting"],
  ]);
  assert.equal(guideRows(measure, strings, true)[1].button, "measure");
  const release = view(
    [
      ["probe_touched", "done"],
      ["release", "waiting"],
    ],
    { hold: 1 },
  );
  assert.equal(guideRows(release, strings, true)[1].button, "release");
  const source_ = source("components/panel/ToolChangeGuide.tsx");
  assert.equal((source_.match(/onConfirm\(row\.row\)/g) ?? []).length, 1, "one press path");
});

test("S7-C13: no You row carries a button before the connector offers them", () => {
  const v = view([["spindle_off", "waiting"]], { offered: false });
  assert.equal(guideRows(v, strings, true)[0].button, null);
  assert.equal(waitingForYou(guideRows(v, strings, true)), null);
});

test("S7-C20: a member sees the rows read-only and no button", () => {
  const v = view([["spindle_off", "waiting"]]);
  assert.equal(guideRows(v, strings, false)[0].button, null);
  const component = source("components/panel/ToolChangeGuide.tsx");
  assert.ok(component.includes("Waiting for an owner"));
  assert.ok(component.includes("owner && retryable(view)"), "Retry probe is the owner's");
});

test("S7-C9: a probe that did not touch is the failed row, the confirmed rows stay and Retry is offered", () => {
  const v = view(
    [
      ["plate_in_place", "confirmed"],
      ["probe_touched", "failed"],
    ],
    { hold: null, failure: { code: "probe_no_contact", text: "ALARM:5" } },
  );
  const rows = guideRows(v, strings, true);
  assert.equal(rows[0].state, "confirmed");
  assert.equal(rows[1].current, true);
  assert.equal(rows[1].button, null, "an Automatic row takes no button");
  assert.equal(retryable(v), true);
  assert.equal(retryable(view([], { failure: { code: "probe_closed" } })), false);
});

test("S7-C19: the heading names the change and its tool; the reference run has its own", () => {
  assert.deepEqual(guideHeading(view([]), 2), { title: "Tool change 1 of 2", tool: "T2" });
  assert.deepEqual(guideHeading(view([], { reference: true, tool: 1 }), 2), { title: "Reference tool", tool: "T1" });
});

test("S7-C15: the component says no fact the controller did not report, and the strings come from the editor", () => {
  const component = source("components/panel/ToolChangeGuide.tsx");
  const lib = source("lib/toolChange.ts");
  for (const phrase of ["motors locked", "spindle off", "drives held"]) {
    assert.ok(!component.toLowerCase().includes(phrase) && !lib.toLowerCase().includes(phrase), phrase);
  }
  assert.ok(component.includes("cnc_tool_change_strings_json") && component.includes("cnc_tool_change_failure_json"));
  assert.ok(!/toast|notice/i.test(component), "no success notice");
});

test("S7-C14: the guide leaves the focus alone and a double press never confirms two rows", () => {
  const component = source("components/panel/ToolChangeGuide.tsx");
  assert.ok(!component.includes(".focus("), "focus never moves by itself");
  assert.ok(component.includes("CONFIRM_GUARD_MS"));
});

test("the controls footer draws the guide from the status and is quiet while it shows", () => {
  const controls = source("components/panel/MachineControls.tsx");
  assert.ok(controls.includes("status?.change ?") && controls.includes("<ToolChangeGuide"));
  assert.ok(controls.includes("Boolean(status?.change) ||"));
});
