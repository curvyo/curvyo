// `specs/3q0n-machine-setup-and-jog` slice 7 (S7-C24, S7-C25, S7-C11, S7-C18): the Set up steps of
// the tool change (which steps a scenario has, what Next waits for, what "I don't know" may
// guess, the words of the summaries), the announcer's rules and the places the rules are read off
// the source. The session's checks (travel, numbers) are tested in `curvyo-editor-wasm`.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import type { GuideView } from "../src/lib/connectorText.ts";
import { stepFooter } from "../src/lib/machineSetupView.ts";
import { type RowText, announce, guideRows } from "../src/lib/toolChange.ts";
import {
  type ChangeDraft,
  changeAnswered,
  changeSteps,
  changeSummary,
  changeTitle,
  draftOfStored,
  mmText,
  parseMm,
  sessionDraft,
  setHereCause,
} from "../src/lib/toolChangeSetup.ts";

const SRC = path.resolve(import.meta.dirname, "..", "src");
const source = (rel: string) => readFileSync(path.join(SRC, rel), "utf8");

test("S7-C24: Manual has two steps after Test runs and a measuring scenario three; the footer counts them", () => {
  assert.deepEqual(changeSteps("manual"), ["tool", "position"]);
  for (const s of ["plate", "sensor", "plate_on_stock"] as const) {
    assert.deepEqual(changeSteps(s), ["tool", "position", "target"]);
  }
  assert.equal(stepFooter(5, 7), "Step 6 of 7");
  assert.equal(stepFooter(5, 8), "Step 6 of 8");
  // A laser keeps its five.
  assert.equal(stepFooter(1), "Step 2 of 5");
  assert.equal(changeTitle("target", "plate"), "Plate position");
  assert.equal(changeTitle("target", "sensor"), "Sensor position");
  assert.equal(changeTitle("target", "plate_on_stock"), "Plate on the workpiece");
});

test("S7-C24: Next waits for every answer of the step; the safe Z and a position are never guessed", () => {
  assert.equal(changeAnswered("tool", {}), false);
  assert.equal(changeAnswered("tool", { scenario: "manual" }), true);
  assert.equal(changeAnswered("position", {}), false);
  assert.equal(changeAnswered("position", { safe_z: -5 }), true);
  assert.equal(changeAnswered("position", { safe_z: -5, where: "position", change_at: [-10, undefined] }), false);
  assert.equal(changeAnswered("position", { safe_z: -5, where: "position", change_at: [-10, -20] }), true);
  const plate: ChangeDraft = { scenario: "plate", at: [-100, -50] };
  assert.equal(changeAnswered("target", plate), false, "the thickness is missing");
  assert.equal(changeAnswered("target", { ...plate, thickness: 10 }), true);
  assert.equal(changeAnswered("target", { scenario: "sensor", at: [-288, -15] }), false, "the top is missing");
  assert.equal(changeAnswered("target", { scenario: "sensor", at: [-288, -15], top: -45 }), true);
  assert.equal(changeAnswered("target", { scenario: "plate_on_stock", thickness: 10 }), true, "the stock's centre");
  assert.equal(changeAnswered("target", { scenario: "plate_on_stock", thickness: 10, stock_where: "position", stock_at: [5, undefined] }), false);
});

test("S7-C24: the session gets 'where it stops' as no position and a half pair only for its check", () => {
  const draft: ChangeDraft = { scenario: "plate", safe_z: -5, where: "stops", change_at: [-1, -2], at: [-100, undefined], thickness: 10 };
  const whole = sessionDraft(draft);
  assert.equal(whole.change_at, null);
  assert.equal(whole.at, undefined, "a half pair is not sent");
  assert.deepEqual(sessionDraft(draft, true).at, [-100, 0], "checked with the other axis at 0");
  assert.deepEqual(sessionDraft({ ...draft, where: "position" }).change_at, [-1, -2]);
});

test("S7-C24: the summaries read as the notes write them and a skipped step reads 'As today'", () => {
  assert.equal(changeSummary("tool", { scenario: "manual" }, false), "Manual");
  assert.equal(changeSummary("tool", { scenario: "sensor", feed: 50, max: 30 }, false), "Tool length sensor · 50 mm/min, at most 30 mm");
  assert.equal(changeSummary("position", { safe_z: -2, where: "stops" }, false), "Safe Z −2.000 · where it stops");
  assert.equal(changeSummary("position", { safe_z: -2, where: "position", change_at: [150, 20] }, false), "Safe Z −2.000 · X 150.000 Y 20.000");
  assert.equal(changeSummary("target", { scenario: "sensor", at: [288, 15], top: -45 }, false), "X 288.000 Y 15.000 · top -45.000");
  assert.equal(changeSummary("target", { scenario: "plate", at: [20, 20], thickness: 15 }, false), "X 20.000 Y 20.000 · plate 15.000 mm");
  assert.equal(changeSummary("target", { scenario: "plate_on_stock", thickness: 15 }, false), "Plate 15.000 mm · at the stock's centre");
  assert.equal(changeSummary("position", { safe_z: -2 }, true), "As today");
});

test("S7-C24: numbers are typed with commas or the readout's minus; a stored description reads back as a draft", () => {
  assert.equal(parseMm("1,234.5"), 1234.5);
  assert.equal(parseMm("−2.000"), -2);
  assert.equal(parseMm("x"), null);
  assert.equal(parseMm(""), null);
  assert.equal(mmText(-2), "-2.000");
  const d = draftOfStored({ scenario: "sensor", safe_z: -5, at: [-288, -15], top: -45, feed: 50, max: 30, change_at: null, stock_at: null });
  assert.equal(d.where, "stops");
  assert.deepEqual(d.at, [-288, -15]);
  assert.equal(d.top, -45);
  assert.equal(draftOfStored(null).scenario, undefined);
});

test("S7-C24, S7-C25: Set from here is greyed with the cause, and only an Idle machine that reported a position gives one", () => {
  const here: [number, number, number] = [-1, -2, -3];
  assert.equal(setHereCause(true, null, "Idle", here), "Not available in the browser");
  assert.equal(setHereCause(false, "Connection lost", "Idle", here), "Connection lost");
  assert.equal(setHereCause(false, null, "Running", here), "The machine is Running");
  assert.equal(setHereCause(false, null, null, null), "Not connected");
  assert.equal(setHereCause(false, null, "Idle", null), "No position reported");
  assert.equal(setHereCause(false, null, "Idle", here), null);
});

test("S7-C24, S7-C25: the steps exist for a mill with the session's facts only, 'I don't know' only on Tool change, Skip leaves tool changes as today", () => {
  const tab = source("components/machinePane/SetupTab.tsx");
  assert.match(tab, /useToolChangeSetup\(profileId, io, workbenches, mill\)/);
  // A member has no Set up tab at all (`machine_setup_view_json` says unavailable) and a laser no facts.
  assert.match(tab, /change\.facts === null \? \[\] : changeSteps/);
  const steps = source("components/machinePane/ToolChangeSteps.tsx");
  const unknown = steps.indexOf("I don&apos;t know");
  assert.ok(unknown > steps.indexOf('step === "tool" ? ('), "the button is inside the Tool change branch");
  assert.equal(steps.split("I don&apos;t know").length - 1, 1);
  // Nothing is written by a Skip: the store runs only when no step was skipped.
  assert.match(steps, /writes = last && setup\.skipped\.length === 0;[\s\S]*writes \? setup\.store\(\)/);
  assert.doesNotMatch(steps, /toast|notice\(|Saved|stored\./i, "no success notice");
});

const strings: RowText[] = [
  { row: "stopped", label: "Stopped", chip: "Automatic" },
  { row: "tool_in", label: "Tool is in", chip: "You" },
  { row: "release", label: "Release", chip: "You" },
];

function view(rows: [string, GuideView["rows"][number]["state"]][], extra: Partial<GuideView> = {}): GuideView {
  return {
    change: 0,
    tool: 2,
    hold: 0,
    rows: rows.map(([row, state]) => ({ row, state })),
    offered: true,
    ready: false,
    reference: false,
    failure: null,
    ...extra,
  } as GuideView;
}
const rowsOf = (v: GuideView) => guideRows(v, strings, true);
const none = () => null;

test("S7-C11: the announcer says the start once, each You row that becomes current once, and the end as an alert", () => {
  const start = view([["stopped", "waiting"], ["tool_in", "waiting"]]);
  assert.deepEqual(announce(null, start, rowsOf, none), { polite: "Tool change 1, T2", alert: null });
  const ticking = view([["stopped", "done"], ["tool_in", "waiting"]]);
  assert.equal(announce(start, ticking, rowsOf, none).polite, "Waiting for you: Tool is in");
  assert.equal(announce(ticking, ticking, rowsOf, none).polite, null, "said once");
  const next = view([["stopped", "done"], ["tool_in", "confirmed"], ["release", "waiting"]]);
  assert.equal(announce(ticking, next, rowsOf, none).polite, "Waiting for you: Release");
  assert.deepEqual(announce(next, null, rowsOf, none), { polite: null, alert: "Tool change ended" });
  assert.deepEqual(announce(null, null, rowsOf, none), { polite: null, alert: null });
});

test("S7-C11: a failure is an alert once, and the guide has no live region of its own", () => {
  const ok = view([["stopped", "done"], ["tool_in", "waiting"]]);
  const failed = view([["stopped", "done"], ["tool_in", "failed"]], { failure: { code: "probe_no_contact", text: "ALARM:5" } as GuideView["failure"] });
  const words = (v: GuideView) => (v.failure ? "Probe did not touch." : null);
  assert.equal(announce(ok, failed, rowsOf, words).alert, "Probe did not touch.");
  assert.equal(announce(failed, failed, rowsOf, words).alert, null, "once");
  assert.doesNotMatch(source("components/panel/ToolChangeGuide.tsx"), /role="status"|role="alert"|aria-live/);
  assert.match(source("components/panel/MachineControls.tsx"), /<ToolChangeAnnouncer view=\{status\?\.change \?\? null\}/);
});

test("S7-C18: the Play bar and the 3D footer read the editor's tool line, which carries the guide's step names", () => {
  assert.match(source("components/PlayBar.tsx"), /playSecondLine\(view\?\.toolLine, material\)/);
  assert.match(source("components/cnc3d/PanelFooter.tsx"), /view\?\.toolLine/);
});
