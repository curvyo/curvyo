// `specs/0150-operation-always-has-numbers` criteria 30 and 33: the view carries the pick
// "Material for all operations", and its value is the material's name, "Mixed" or "Own numbers".
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { allPickValue } from "../src/lib/operationSettingsRows.ts";
import { decodeOperationsView } from "../src/lib/operationsView.ts";

const FILE = new URL("../../curvyo-editor-wasm/tests/fixtures/operations_view/empty.json", import.meta.url);

function fixture(): Record<string, unknown> {
  return JSON.parse(readFileSync(FILE, "utf8")) as Record<string, unknown>;
}

test("criterion 30: a laser page's view decodes the pick, a family page's has none", () => {
  const view = decodeOperationsView(fixture());
  assert.deepEqual(view?.allMaterial, { id: null, name: null, mixed: false, disabled: [] });
  assert.equal(decodeOperationsView({ ...fixture(), all_material: null })?.allMaterial, null);
  assert.equal(decodeOperationsView({ ...fixture(), all_material: { id: 3 } }), null, "a wrong shape decodes to nothing");
});

test("criterion 33: the value is the name, Mixed, or Own numbers", () => {
  assert.deepEqual(allPickValue({ name: "Birch", mixed: false }), { text: "Birch", mixed: false });
  assert.deepEqual(allPickValue({ name: null, mixed: true }), { text: "Mixed", mixed: true });
  assert.deepEqual(allPickValue({ name: null, mixed: false }), { text: "Own numbers", mixed: false });
});
