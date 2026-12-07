// `specs/rdah-page-drop-keeps-active` criterion 5 (amends `specs/0165` criterion 3): a library drop
// onto a slot of another laser page names that page for the put and never activates it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

function source(file: string): string {
  return readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");
}

test("a library drop lands on its page without activating it", () => {
  const drag = source("lib/libraryDrag.tsx");
  assert.match(drag, /set_slot_landing_page\(last\.page\)/);
  assert.doesNotMatch(drag, /activate_page(_in_place)?\(/);
});
