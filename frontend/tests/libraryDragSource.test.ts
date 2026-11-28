// `specs/0165` criterion 3, found on the way: a library drop onto a slot of another laser page
// switches the page in place, as every canvas drop does; the view stays.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

function source(file: string): string {
  return readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");
}

test("a library drop activates its page in place", () => {
  const drag = source("lib/libraryDrag.tsx");
  assert.match(drag, /activate_page_in_place\(last\.page\)/);
  assert.doesNotMatch(drag, /\.activate_page\(/);
});
