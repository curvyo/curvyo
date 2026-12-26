// `specs/3q0n-machine-setup-and-jog` slice 9, S9-C22: the Set up steps of a tool changer (which
// steps it has, what Next waits for, what is sent to the session, the summaries, the places the
// rules are read off the source). The session's checks (S9-C1) are tested in `curvyo-editor-wasm`.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import {
  type ChangeDraft,
  changeAnswered,
  changeSteps,
  changeSummary,
  changeTitle,
  draftOfStored,
  sessionDraft,
} from "../src/lib/toolChangeSetup.ts";

const SRC = path.resolve(import.meta.dirname, "..", "src");
const source = (rel: string) => readFileSync(path.join(SRC, rel), "utf8");

const full: ChangeDraft = {
  scenario: "changer",
  path: "written",
  drawbar: "M8",
  dwell: 1.5,
  safe_z: -5,
  at: [-288, -15],
  top: -45,
  pockets: [{ tool: 1, at: [-20, -20], pick_z: -30 }],
};

test("s9_c22_a_changer_has_four_steps_beside_the_scenarios_of_slice_7", () => {
  assert.deepEqual(changeSteps("changer"), ["tool", "changer", "magazine", "target"]);
  assert.deepEqual(changeSteps("sensor"), ["tool", "position", "target"]);
  assert.equal(changeTitle("changer", "changer"), "Tool changer");
  assert.equal(changeTitle("magazine", "changer"), "Magazine");
  assert.equal(changeTitle("target", "changer"), "Sensor position");
});

test("s9_c22_next_waits_for_every_answer_and_a_position_or_height_is_never_guessed", () => {
  assert.equal(changeAnswered("changer", { scenario: "changer" }), false);
  assert.equal(changeAnswered("changer", { scenario: "changer", path: "written", safe_z: -5 }), false, "the drawbar is open");
  assert.equal(changeAnswered("changer", full), true);
  assert.equal(changeAnswered("changer", { scenario: "changer", path: "controller_macro", safe_z: -5 }), true, "no drawbar for the macro");
  assert.equal(changeAnswered("magazine", { ...full, pockets: [] }), false, "no pocket is no magazine");
  assert.equal(changeAnswered("magazine", { ...full, pockets: [{ tool: 1, at: [-20, undefined], pick_z: -30 }] }), false, "half a position");
  assert.equal(changeAnswered("magazine", { ...full, pockets: [{ tool: 1, at: [-20, -20] }] }), false, "the pick Z is open");
  assert.equal(changeAnswered("magazine", full), true);
  assert.equal(changeAnswered("target", full), true);
  assert.equal(changeAnswered("target", { ...full, top: undefined }), false);
});

test("s9_c22_the_session_gets_the_changer_with_whole_pockets_only_and_no_change_position", () => {
  const draft: ChangeDraft = { ...full, where: "position", change_at: [-1, -2], pockets: [...(full.pockets ?? []), { tool: 2, at: [-20, undefined], pick_z: -30 }] };
  const sent = sessionDraft(draft) as Record<string, unknown>;
  assert.deepEqual(sent.pockets, [{ tool: 1, at: [-20, -20], pick_z: -30 }]);
  assert.equal(sent.change_at, null);
  assert.equal(sent.path, "written");
  assert.equal(sent.drawbar, "M8");
  // A slice 7 scenario sends none of it.
  assert.equal("pockets" in sessionDraft({ scenario: "sensor", safe_z: -5 }), false);
});

test("s9_c22_a_stored_changer_reads_back_and_its_summaries_are_one_line_each", () => {
  const stored = {
    scenario: "changer", path: "written", drawbar: "M8", dwell: 1.5, safe_z: -5, at: [-288, -15], top: -45, feed: 50, max: 40,
    pockets: [{ tool: 1, at: [-20, -20], pick_z: -30 }, { tool: 2, at: [-20, -60], pick_z: -30 }],
    route: [[-100, -100]],
  };
  const d = draftOfStored(stored);
  assert.equal(d.pockets?.length, 2);
  assert.deepEqual(d.route, [[-100, -100]]);
  assert.equal(changeSummary("changer", d, false), "Curvyo writes the moves · drawbar M8, 1.5 s · safe Z −5.000");
  assert.equal(changeSummary("magazine", d, false), "2 pockets");
  assert.equal(changeSummary("magazine", { ...d, pockets: [{ tool: 1 }] }, false), "1 pocket");
  assert.equal(changeSummary("target", d, false), "X -288.000 Y -15.000 · top -45.000");
  assert.equal(changeSummary("magazine", d, true), "As today");
});

test("s9_c22_the_macro_needs_grbl_hal_skip_writes_nothing_and_there_is_no_hint_or_notice", () => {
  const steps = source("components/machinePane/ChangerSteps.tsx");
  assert.match(steps, /Needs grblHAL/);
  assert.match(steps, /macroOk/);
  // Pockets are deleted with the inline confirm, not a dialog.
  assert.match(steps, /useDeleteArm/);
  assert.doesNotMatch(steps, /toast|notice\(|Saved|dialog/i);
  const tool = source("components/machinePane/ToolChangeSteps.tsx");
  assert.match(tool, /Fix the pockets first/);
  // The same last-step rule as slice 7: the store runs only when no step was skipped.
  assert.match(tool, /writes = last && setup\.skipped\.length === 0;[\s\S]*writes \? setup\.store\(\)/);
  assert.equal(tool.split("I don&apos;t know").length - 1, 1, "only on Tool change");
});
