// `specs/yccg-cloud` UX review M2, M3, S2, S3 (ux-notes 22.3, 22.13): a wrong code says the tries the
// connector still allows (counted per slot by this device, never "0 attempts left" at the first);
// Pair closes the form, opens the new row and focuses its header; Pair has the Apply look; the Code
// field shows the invalid look after a failure until the next input.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const source = (rel: string) => readFileSync(new URL(`../src/${rel}`, import.meta.url), "utf8");

test("m2 the wrong codes are counted per slot and passed to the next try", () => {
  const hook = source("hooks/useEnrol.ts");
  assert.match(hook, /joined\.count_wrong_before\(wrongBySlot\.current\.get\(joinedSlot\) \?\? 0\);/);
  assert.match(hook, /wrongBySlot\.current\.set\(slot\.current, \(wrongBySlot\.current\.get\(slot\.current\) \?\? 0\) \+ 1\);/);
  const form = source("components/workbench/ConnectorsSection.tsx");
  assert.doesNotMatch(form, /connector_enrol_wrong_code\(step\.triesLeft \?\? 0\)/, "no made-up 0");
});

test("m3 Pair closes the form, opens the new row and focuses its header", () => {
  const form = source("components/workbench/ConnectorsSection.tsx");
  assert.match(form, /if \(enrol\.done !== null\) \{\s*setForm\(false\);\s*setFocusRoom\(enrol\.done\);/);
  assert.match(form, /next\.add\(enrol\.done\);\s*setOpen\(next\);\s*writeOpen\(next\);/);
  assert.match(form, /focus=\{focusRoom === row\.room\}/);
  assert.match(source("hooks/useEnrol.ts"), /setDone\(roomHex\);/);
});

test("s2 s3 Pair in the Apply look and the Code field's invalid look", () => {
  const form = source("components/workbench/ConnectorsSection.tsx");
  assert.match(form, /className=\{`\$\{BUTTON\} \$\{APPLY\} w-\[76px\]`\} onClick=\{enrol\.pair\}/);
  assert.match(form, /aria-invalid=\{invalid \|\| undefined\}/);
  assert.match(form, /fieldClass\(\{ invalid, extra:/);
});
