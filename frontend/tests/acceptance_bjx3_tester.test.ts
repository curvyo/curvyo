// `specs/bjx3-safety-notices` slice 1, criteria 2, 3 and 6 as far as no DOM reaches them: the 400 ms
// guard, what closes the checklist (the arm rule: job change, Send no longer possible, name no
// longer "start"), that Confirm runs the armed path and that a tick is stored only on a Confirm
// with the tick set. Escape, a press outside and focus leaving are read from the component's
// source; their press needs a browser.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import { CONFIRM_GUARD_MS } from "../src/lib/jobList.ts";
import { armEnds, ignoredKey, sendPress } from "../src/lib/sendArm.ts";

const SRC = path.resolve(import.meta.dirname, "..", "src");
const read = (rel: string) => readFileSync(path.join(SRC, rel), "utf8");

test("2: the guard is 400 ms and a held Enter or Space never confirms", () => {
  assert.equal(CONFIRM_GUARD_MS, 400);
  assert.equal(ignoredKey("Enter", true), true);
  assert.equal(ignoredKey(" ", true), true);
  assert.equal(ignoredKey("Enter", false), false);
  const checklist = read("components/panel/SafetyChecklist.tsx");
  assert.match(checklist, /performance\.now\(\) - opened\.current >= CONFIRM_GUARD_MS/);
  assert.match(checklist, /ignoredKey\(event\.key, event\.repeat\)/);
});

test("3: the job changing, Send not possible or the name no longer starting close it", () => {
  assert.equal(armEnds(true, true, true, 5, 5), false, "same job, still possible: stays open");
  assert.equal(armEnds(true, true, true, 6, 5), true, "job changed");
  assert.equal(armEnds(true, true, false, 5, 5), true, "Send no longer possible");
  assert.equal(armEnds(true, false, true, 5, 5), true, "the press no longer starts");
  // No timeout: nothing in the checklist or its host sets one.
  assert.doesNotMatch(read("components/panel/SafetyChecklist.tsx"), /setTimeout/);
  assert.doesNotMatch(read("components/panel/OutputActions.tsx"), /setTimeout/);
});

test("3: Cancel, Escape, a press outside and focus leaving each cancel; none confirms", () => {
  const text = read("components/panel/SafetyChecklist.tsx");
  assert.match(text, /event\.key === "Escape"[\s\S]{0,120}onCancel\(false\)/);
  assert.match(text, /addEventListener\("pointerdown", outside, true\)/);
  assert.match(text, /!event\.currentTarget\.contains\(next\)\) onCancel\(true\)/);
  assert.match(text, /onClick=\{\(event\) => onCancel\(event\.detail > 0\)\}/);
  const host = read("components/panel/OutputActions.tsx");
  const cancel = host.slice(host.indexOf("onCancel={"), host.indexOf("onConfirm={"));
  assert.doesNotMatch(cancel, /hide\(|api\.send|writeTick/, "Cancel sends nothing and stores nothing");
});

test("5, 6: Confirm stores the tick only with the tick set and then runs the armed path", () => {
  const host = read("components/panel/OutputActions.tsx");
  const confirm = host.slice(host.indexOf("onConfirm={"));
  assert.match(confirm, /if \(tick\) safety\.hide\(notice\)/);
  assert.equal((host.match(/safety\.hide\(/g) ?? []).length, 1, "hide is called nowhere else");
  assert.match(confirm, /armed: true/);
  // The hook is the only writer.
  const hook = read("hooks/useSafetyNotices.ts");
  assert.equal((hook.match(/writeTick\(/g) ?? []).length, 1);
  // Pressing Confirm after the job became held only sends.
  assert.equal(sendPress({ pressable: true, starts: true, armed: true, fresh: () => false }), "send");
  assert.equal(sendPress({ pressable: true, starts: true, armed: true, fresh: () => true }), "sendAndStart");
});

test("12: no tooltip, toast or notice around the tick and Confirm", () => {
  const text = read("components/panel/SafetyChecklist.tsx") + read("components/panel/OutputActions.tsx") + read("hooks/useSafetyNotices.ts");
  assert.doesNotMatch(text, /Tooltip|toast|sonner|notify|title=/);
});
