// Tester's acceptance tests of spec `cac8` slices 1 and 2 at the frontend (criteria 6, 7, 11 and the
// block's edges): what the block reads from the session's answer, a controller without settings,
// the announcement rule of the live region, and the removals of 0131's laser-only pieces. Written
// from the specification and the UX notes before the implementation's tests were read; the helpers
// were read for their exported names only. Session-level behaviour (Take, Undo, the rows of a real
// machine) is in curvyo-editor-wasm/tests/acceptance_cac8_tester.rs.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import { announceText, decodeBlock, settingsJson } from "../src/lib/machineDifferences.ts";

const SRC = path.resolve(import.meta.dirname, "..", "src");

function walk(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = path.join(dir, name);
    return statSync(full).isDirectory() ? walk(full) : [full];
  });
}

// ---- The session's answer read by the block ----

test("cac8_edge_a_controller_without_settings_shows_no_block", () => {
  // The session answers null when the controller reported no settings (UX 3: nothing shows).
  assert.equal(decodeBlock("null"), null);
  assert.equal(decodeBlock('{"reported":false,"rows":[]}'), null);
  assert.equal(decodeBlock("not json"), null, "a damaged answer is no block, not an error");
});

test("cac8_c02_a_reported_machine_with_nothing_different_has_no_rows", () => {
  const block = decodeBlock('{"reported":true,"rows":[]}');
  assert.ok(block, "reported is a block with its place");
  assert.equal(block.rows.length, 0, "no row, so no Take button either");
});

test("cac8_c02_the_customer_row_is_passed_through_with_its_name_and_text", () => {
  const block = decodeBlock(
    JSON.stringify({
      reported: true,
      rows: [
        {
          key: "work-area",
          name: "Work area",
          text: "400 × 400 → 300 × 400 mm",
          spoken: "Curvyo 400 × 400 mm, machine 300 × 400 mm",
        },
      ],
    }),
  );
  assert.ok(block);
  assert.equal(block.rows.length, 1);
  assert.equal(block.rows[0]?.name, "Work area");
  assert.equal(block.rows[0]?.text, "400 × 400 → 300 × 400 mm");
});

test("cac8_edge_settings_of_a_controller_without_them_are_the_text_null", () => {
  assert.equal(settingsJson(undefined), "null");
  assert.equal(settingsJson(null), "null");
  assert.equal(settingsJson({ travel: [300, 400] }), '{"travel":[300,400]}');
});

// ---- The live region (UX 8): only when the set of differing fields goes from empty or gains one ----

test("cac8_c02_the_live_line_is_said_when_differences_appear", () => {
  assert.notEqual(announceText([], ["Work area"]), "");
  assert.ok(announceText([], ["Work area"]).includes("Work area"));
});

test("cac8_c02_the_live_line_is_said_when_a_field_is_added_not_when_values_change", () => {
  assert.ok(announceText(["Work area"], ["Work area", "Z travel"]).includes("Z travel"));
  assert.equal(announceText(["Work area"], ["Work area"]), "", "no repeat for the same set");
});

test("cac8_c02_the_live_line_is_silent_after_take_when_the_block_leaves", () => {
  assert.equal(announceText(["Work area"], []), "");
});

// ---- Criterion 11: 0131's laser-only pieces are gone from the interface ----

test("cac8_c11_read_from_machine_and_use_machine_size_are_gone_from_the_source", () => {
  const offenders: string[] = [];
  for (const file of walk(SRC)) {
    if (!/\.(tsx?|css|json)$/.test(file)) continue;
    const text = readFileSync(file, "utf8");
    // A label in the interface is the text between quotes or tags; a comment is not the DOM.
    if (/Use machine size|["'>]Read from machine["'<]/.test(text)) {
      offenders.push(path.relative(SRC, file));
    }
  }
  assert.deepEqual(offenders, [], "no button or line of 0131 or 0174 remains");
});

test("cac8_c11_the_size_offer_component_is_removed", () => {
  assert.equal(
    existsSync(path.join(SRC, "components", "workbench", "MachineSizeOffer.tsx")),
    false,
  );
});
