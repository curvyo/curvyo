// Run with `npm test`. The shell rules of the slice 3 types (`specs/0170-qr-studio`): the picker's
// symbols and groups, which rows are pick lists, Compact's tooltip, the fix that writes to another row,
// and the guard that no row of slice 3 is a slider or a value field (`useSliderWheel`).

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { PICK_KEYS, TOGGLE_SYMBOLS, TYPE_SYMBOLS, compactTooltip, fixTarget, typeRows } from "../src/lib/qrContentView.ts";

const IDS = ["text", "url", "wifi", "contact", "phone", "email", "sms", "calendar", "location", "payment", "crypto", "social", "media", "file", "product", "smart_home", "json"];

test("every type of the picker has its own symbol, and Social, Crypto and Media have no brand glyph", () => {
  for (const id of IDS) {
    assert.ok(TYPE_SYMBOLS[id], id);
  }
  assert.equal(new Set(IDS.map((id) => TYPE_SYMBOLS[id])).size, IDS.length, "no two types share a symbol");
  assert.deepEqual(
    ["calendar", "payment", "crypto", "social", "media", "file", "product", "smart_home", "json"].map((id) => TYPE_SYMBOLS[id]),
    ["CalendarDays", "Landmark", "Coins", "AtSign", "Play", "FileText", "Package", "House", "Braces"],
  );
});

test("the picker rows carry their groups in the order of the UX table", () => {
  const rows = typeRows(
    IDS.map((id) => ({ id, label: id, detail: "x", group: id === "payment" || id === "crypto" ? "Payments" : "Other" })),
  );
  assert.deepEqual(rows.filter((row) => row.group === "Payments").map((row) => row.symbol), ["Landmark", "Coins"]);
});

test("the Platform choice has eleven options, so it is a pick list like the Map", () => {
  assert.equal(PICK_KEYS.has("social_platform"), true);
  assert.equal(PICK_KEYS.has("location_map"), true);
  assert.equal(PICK_KEYS.has("payment_version"), false, "two options stay a segmented strip");
});

test("the on/off rows of the forms have their own symbols", () => {
  assert.equal(TOGGLE_SYMBOLS.calendar_all_day, "CalendarDays");
  assert.equal(TOGGLE_SYMBOLS.json_validate, "CheckCheck");
});

test("Compact's tooltip states the saving before the press", () => {
  assert.equal(compactTooltip(120), "Saves 120 bytes");
  assert.equal(compactTooltip(1), "Saves 1 byte");
});

test("a fix writes to its own row unless it names another: Set to M writes the error correction", () => {
  assert.equal(fixTarget({}, "content"), "content");
  assert.equal(fixTarget({ key: "ec" }, "content"), "ec");
});

test("slice 3 adds no slider or value field: the amounts are text fields, so no wheel can change one", () => {
  const form = readFileSync(new URL("../src/components/panel/QrContentGroup.tsx", import.meta.url), "utf8");
  for (const word of ["ValueField", "Slider", "type=\"range\"", "NumberField"]) {
    assert.equal(form.includes(word), false, word);
  }
});
