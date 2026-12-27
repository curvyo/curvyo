// Run with `npm test`. The Type pick list's rules (`specs/0170-qr-studio` UX notes section 2): group
// captions, the chosen row, first-letter type-ahead; and that the other callers of the shared list
// draw what they always drew.

import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { test } from "node:test";

import { groupRuns, isTypeAheadKey, nextByLetter, openingIndex } from "../src/lib/qrContentView.ts";

test("rows of one group sit in one run under their caption", () => {
  const runs = groupRuns([
    { id: "a", group: "Basics" },
    { id: "b", group: "Basics" },
    { id: "c", group: "Contact" },
  ]);
  assert.deepEqual(
    runs.map((run) => [run.caption, run.rows.map((r) => r.id)]),
    [
      ["Basics", ["a", "b"]],
      ["Contact", ["c"]],
    ],
  );
});

test("a list with no groups is one run without a caption, so its callers draw what they always drew", () => {
  const runs = groupRuns([{ id: "a" }, { id: "b" }]);
  assert.equal(runs.length, 1);
  assert.equal(runs[0].caption, "");
  assert.equal(runs[0].rows.length, 2);
  assert.deepEqual(groupRuns([]), []);
});

test("the list opens on the chosen row, else the first", () => {
  assert.equal(openingIndex([false, true, false]), 1);
  assert.equal(openingIndex([false, false]), 0);
  assert.equal(openingIndex([]), 0);
});

test("a letter jumps to the next row starting with it and wraps", () => {
  const names = ["Text", "URL", "Wi-Fi", "SMS", "Social", "Smart home"];
  assert.equal(nextByLetter(names, 0, "s"), 3);
  assert.equal(nextByLetter(names, 3, "s"), 4);
  assert.equal(nextByLetter(names, 4, "S"), 5);
  assert.equal(nextByLetter(names, 5, "s"), 3, "wraps round");
  assert.equal(nextByLetter(names, 2, "q"), 2, "no row starts with it: stay");
  assert.equal(nextByLetter([], 0, "s"), 0);
  assert.equal(nextByLetter(names, 0, "ab"), 0, "one character only");
});

test("only a plain printable key is type-ahead", () => {
  assert.equal(isTypeAheadKey("s", false, false, false), true);
  assert.equal(isTypeAheadKey("s", true, false, false), false);
  assert.equal(isTypeAheadKey(" ", false, false, false), false, "space chooses");
  assert.equal(isTypeAheadKey("Enter", false, false, false), false);
});

function sources(dir: URL): URL[] {
  return readdirSync(dir).flatMap((name) => {
    const url = new URL(name, dir);
    if (statSync(url).isDirectory()) {
      return name === "wasm-bindings" ? [] : sources(new URL(`${name}/`, dir));
    }
    return /\.tsx$/.test(name) ? [url] : [];
  });
}

test("no other caller of InlinePickList passes the new group, symbol or chosen-row props", () => {
  const callers = sources(new URL("../src/", import.meta.url)).filter((file) => {
    const name = file.pathname;
    return !name.endsWith("/InlinePickList.tsx") && readFileSync(file, "utf8").includes("<InlinePickList");
  });
  assert.ok(callers.length >= 8, `only ${callers.length} callers found`);
  for (const file of callers) {
    const text = readFileSync(file, "utf8");
    const calls = text.split("<InlinePickList").slice(1);
    for (const call of calls) {
      const head = call.split("/>")[0];
      const studio = /\/(QrContentGroup|QrEntriesRow|AddPagePlus|PageLabelControls|ToolsTab|ToolAddBar)\.tsx$/.test(file.pathname);
      if (!studio) {
        assert.ok(!/\b(group|selected|listClassName):/.test(head), `${file.pathname} draws the new rows`);
        assert.ok(!/\blistClassName=/.test(head), `${file.pathname} sets the list class`);
      }
    }
  }
});
