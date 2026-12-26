import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { type ConfigWrite, WRITE_ALERT_MS, nextStoreStage, stepFailure, writeAlert, writeKeepsDraft } from "../src/lib/machineConfigLink.ts";

// `specs/bkdk-canonical-machine-interface` slice 1b, closing round 4: what a field and the Set up
// steps of a moved machine show of the connector's answer (ux-notes 2.4, 2.6).

const read = (relative: string): string => readFileSync(fileURLToPath(new URL(relative, import.meta.url)), "utf8");
const write = (state: ConfigWrite["state"], text?: string): ConfigWrite => ({ key: "program_header", state, at_ms: 0, ...(text === undefined ? {} : { text }) });

test("S1b-C14 d: Changed by another owner and Connection lost end after 3 s, a refusal stays", () => {
  assert.equal(writeAlert(write("writing"), 0), null);
  assert.equal(writeAlert(write("changed"), 0), "Changed by another owner");
  assert.equal(writeAlert(write("changed"), WRITE_ALERT_MS - 1), "Changed by another owner");
  assert.equal(writeAlert(write("changed"), WRITE_ALERT_MS), null);
  assert.equal(writeAlert(write("lost"), 10), "Not saved: Connection lost");
  assert.equal(writeAlert(write("lost"), WRITE_ALERT_MS), null);
  assert.equal(writeAlert(write("invalid", "spindle.dialect: no"), 60_000), "spindle.dialect: no");
});

test("S1b-C14 c: the typed text stays while the write is on its way, refused or contested, not when lost", () => {
  assert.equal(writeKeepsDraft(null), false);
  assert.equal(writeKeepsDraft(write("writing")), true);
  assert.equal(writeKeepsDraft(write("invalid", "x")), true);
  assert.equal(writeKeepsDraft(write("changed")), true);
  assert.equal(writeKeepsDraft(write("lost")), false);
});

test("S1b-C14 a: the Set up steps tell a refused or contested write under their actions", () => {
  assert.equal(stepFailure(write("writing")), null);
  assert.equal(stepFailure(write("changed")), "Changed by another owner. Nothing was stored.");
  assert.equal(stepFailure(write("lost")), "Not saved: Connection lost");
  assert.equal(stepFailure(write("invalid", "spindle.change.safe_z_mm: 5 is above the Z travel")), "spindle.change.safe_z_mm: 5 is above the Z travel");
});

test("S1b-C14 a: the steps do not arm Next on a lock and hold it while the write is on its way", () => {
  const steps = read("../src/components/machinePane/ToolChangeSteps.tsx");
  assert.match(steps, /lock === null/);
  assert.match(steps, /setup\.write\?\.state === "writing"/);
  assert.match(steps, /stepFailure\(setup\.write\)/);
  const hook = read("../src/hooks/useToolChangeSetup.ts");
  assert.match(hook, /nextStoreStage/, "a moved machine keeps its draft until the connector answers");
  assert.match(steps, /sent\.current/, "the last step closes only when the write is stored");
});

test("S1b-C14 b, c: a refused pick and a held entry field show the write under the field", () => {
  const body = read("../src/components/workbench/MachineBody.tsx");
  const choice = body.slice(body.indexOf('field.kind === "strip" || field.kind === "pick"'));
  assert.match(choice, /<ChoiceField[\s\S]{0,200}\{alertLine\}/, "the pick is followed by the write's sentence");
  assert.match(body, /busy=\{write\?\.state === "writing"\}/);
  assert.match(body, /keep=\{writeKeepsDraft\(write\)\}/);
  assert.match(body, /"pending"/);
  const field = read("../src/components/panel/EntryField.tsx");
  assert.match(field, /aria-busy=\{busy \|\| undefined\}/);
  assert.match(field, /readOnly=\{busy \|\| undefined\}/);
});

test("S1b-C19 e, S1b-C23 f: the block wraps its rows with spoken text inside the form frame; the newer line has the Info glyph", () => {
  const row = read("../src/components/workbench/ConnectorConfigRow.tsx");
  assert.match(row, /rounded-\[5px\] border border-\[color-mix\(in_srgb,var\(--toolbar-icon\)_25%,transparent\)\] p-2/);
  assert.match(row, /flex-wrap/);
  assert.match(row, /className="sr-only">\{row\.spoken\}/);
  assert.doesNotMatch(row, /truncate" title=/, "no truncated row with a title");
  assert.match(row, /<Info size=\{12\} aria-hidden/);
});

test("S1b-C14 a: the last step closes only after the connector stored the description; a refusal keeps it open", () => {
  assert.equal(nextStoreStage("idle", null), "idle");
  assert.equal(nextStoreStage("waiting", write("writing")), "waiting");
  assert.equal(nextStoreStage("waiting", null), "stored");
  assert.equal(nextStoreStage("waiting", write("invalid", "x")), "failed");
  assert.equal(nextStoreStage("waiting", write("changed")), "failed");
  assert.equal(nextStoreStage("waiting", write("lost")), "failed");
  assert.equal(nextStoreStage("failed", null), "failed");
});
