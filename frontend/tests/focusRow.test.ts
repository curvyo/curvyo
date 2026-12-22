// `specs/yccg-cloud` c1 UX pass 2, finding 11: the focus lands on the open document's row.
import assert from "node:assert/strict";
import { test } from "node:test";

import { ROW_TRIES, focusSelectedRow, rowToFocus } from "../src/lib/focusRow.ts";

test("the selected row wins over the first row that is the Tab stop", () => {
  assert.equal(rowToFocus([{ selected: false, tabStop: true }, { selected: false, tabStop: false }, { selected: true, tabStop: false }]), 2);
  assert.equal(rowToFocus([{ selected: false, tabStop: true }, { selected: false, tabStop: false }]), 0);
  assert.equal(rowToFocus([]), -1);
});

test("a row the tree draws a few frames later is waited for, the Tab stop is not focused meanwhile", () => {
  const log: string[] = [];
  let frames = 0;
  const queue: (() => void)[] = [];
  focusSelectedRow(
    () => (++frames > 3 ? () => log.push("selected") : null),
    () => log.push("fallback"),
    (step) => queue.push(step),
  );
  while (queue.length > 0) {
    queue.shift()?.();
  }
  assert.deepEqual(log, ["selected"]);
  assert.equal(frames, 4);
});

test("a row that never shows ends on the fallback after a bounded wait", () => {
  const log: string[] = [];
  let asked = 0;
  const queue: (() => void)[] = [];
  focusSelectedRow(
    () => {
      asked += 1;
      return null;
    },
    () => log.push("fallback"),
    (step) => queue.push(step),
  );
  while (queue.length > 0) {
    queue.shift()?.();
  }
  assert.deepEqual(log, ["fallback"]);
  assert.equal(asked, ROW_TRIES);
});
