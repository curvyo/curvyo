// `specs/3q0n-machine-setup-and-jog` slice 10a: the Settings tab on a file source as far as the shell
// decides it: the diff lines the review draws, the view a session sends for a file, and the wiring a
// source check can see (the diff stands in place of the table, Confirm is the one press that writes,
// no dialog, no hint label, no success notice). The rules (parse, apply, diff) are Rust's.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { decodeSettingsView, diffLines } from "../src/lib/machineSettingsView.ts";

const DIFF = "--- /h/mill.ini\n+++ /h/mill.ini\n@@ -3,3 +3,3 @@\n [AXIS_X]\n-MAX_VELOCITY = 30\n+MAX_VELOCITY = 35\n MIN_LIMIT = -1\n";

test("s10a_c04 the diff is drawn line by line with the kind of each line", () => {
  const lines = diffLines(DIFF);
  assert.deepEqual(
    lines.map((l) => l.kind),
    ["file", "file", "hunk", "context", "del", "add", "context"],
  );
  assert.equal(lines[4]?.text, "-MAX_VELOCITY = 30");
  assert.deepEqual(diffLines(""), []);
});

test("s10a_c04 a view with a review decodes and an older view without one still does", () => {
  const base = { not_read: false, member: false, groups: [], bar: {}, footer: {}, failure: null, lock_line: null, program: null };
  const withReview = decodeSettingsView(
    JSON.stringify({
      ...base,
      source: "linuxcnc_ini",
      review: { name: "mill.ini", diff: DIFF, backup: "A backup", count: 1, confirm: { enabled: true, cause: null, busy: false } },
    }),
  );
  assert.equal(withReview?.review?.count, 1);
  assert.equal(withReview?.source, "linuxcnc_ini");
  const old = decodeSettingsView(JSON.stringify(base));
  assert.equal(old?.review, undefined);
});

test("s10a_c04 the tab shows the diff in place of the table, Confirm writes, and nothing pops open", () => {
  const tab = readFileSync(new URL("../src/components/machinePane/SettingsTab.tsx", import.meta.url), "utf8");
  assert.ok(tab.includes("io.review()"), "Write on a file source opens the diff first");
  assert.ok(tab.includes("Confirm write of"), "the press that writes is named");
  assert.ok(!/<Dialog|AlertDialog|toast\(/.test(tab), "no dialog and no notice");
  assert.ok(tab.includes('"Other keys"'), "the group Other is named for a file source");
  const io = readFileSync(new URL("../src/hooks/useMachineSettingsIo.ts", import.meta.url), "utf8");
  assert.ok(io.includes("fileBase"), "the hash of the file read goes with the write");
});
