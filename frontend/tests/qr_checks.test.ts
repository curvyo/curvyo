// `specs/0170-qr-studio` slice 4 (UX notes 15): the Checks group's data and fields. The words are
// Rust's; here the decoding of the session's JSON, the scale of the conditions fields (downsampling's
// 10 is stored as 0), and the guards: every condition is a Value field with the wheel, no wording
// that promises a scan.

import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { decodeGeneratedView } from "../src/lib/generatedView.ts";
import {
  CONDITION_FIELDS,
  STATE_WORD,
  conditionCount,
  decodeChecks,
  fieldAt,
  fieldParse,
  fieldPosition,
  fieldStep,
  fieldText,
  fieldValue,
  storedValue,
  zeroPosition,
} from "../src/lib/qrChecks.ts";

const field = (key: string) => CONDITION_FIELDS.find((f) => f.key === key)!;

const checks = {
  encoding: { state: "passed", why: [{ id: "checked", text: "Quiet zone 4 modules." }] },
  decoder: { state: "not_run", why: [{ id: "not_run", text: "Press Run decoder test." }] },
  manufacturing: { state: "not_available", why: [{ id: "place", text: "Place the code on a machine page to check it." }] },
  decoded: null,
  decoded_masked: null,
  conditions: { rotation: 0, tilt: 0, growth: 0, blur: 2, contrast_loss: 0, downsample: 0, noise: 0 },
};

test("the session's checks are read, and anything else is no checks", () => {
  const read = decodeChecks(checks)!;
  assert.equal(read.encoding.state, "passed");
  assert.equal(read.decoder.why[0].text, "Press Run decoder test.");
  assert.equal(read.conditions.blur, 2);
  assert.equal(decodeChecks(null), null);
  assert.equal(decodeChecks({ encoding: {} }), null);
  const view = decodeGeneratedView(JSON.stringify({ label: "QR code", known: true, rows: [], checks }));
  assert.equal(view?.checks?.encoding.state, "passed");
  assert.equal(decodeGeneratedView(JSON.stringify({ label: "Gear", known: true, rows: [] }))?.checks, null);
});

test("the seven fields are in the order of the pipeline with the ranges of UX notes 15.5", () => {
  assert.deepEqual(
    CONDITION_FIELDS.map((f) => [f.key, f.min, f.max]),
    [
      ["rotation", -180, 180],
      ["tilt", 0, 60],
      ["growth", -40, 40],
      ["blur", 0, 10],
      ["contrast_loss", 0, 90],
      ["downsample", 1, 10],
      ["noise", 0, 64],
    ],
  );
});

test("downsampling's 10 is the whole raster and is stored as 0", () => {
  const d = field("downsample");
  assert.equal(fieldValue(d, 0), 10);
  assert.equal(fieldText(d, 10), "Off");
  assert.equal(storedValue(d, 10), 0);
  assert.equal(storedValue(d, 12), 0);
  assert.equal(storedValue(d, 3), 3);
  assert.equal(storedValue(d, 0), 1, "below the range reads as 1 pixel per module");
  assert.equal(fieldValue(d, 3), 3);
  assert.equal(fieldText(d, 3), "3");
  // the other fields store what they show
  assert.equal(storedValue(field("blur"), 4), 4);
  assert.equal(fieldText(field("blur"), 0), "Off");
  assert.equal(fieldText(field("growth"), 10), "+10");
  assert.equal(fieldText(field("rotation"), -15), "-15");
});

test("a drag, a key and a typed text land inside the range on the grid", () => {
  const rotation = field("rotation");
  assert.equal(fieldAt(rotation, 0.5, "normal"), 0);
  assert.equal(fieldAt(rotation, 1, "normal"), 180);
  assert.equal(fieldAt(rotation, 0.5 + 17 / 360, "coarse"), 15);
  assert.equal(fieldStep(rotation, 179, 5, "normal"), 180);
  assert.equal(fieldStep(rotation, 0, 1, "coarse"), 15);
  assert.equal(fieldStep(field("blur"), 0, -1, "normal"), 0);
  assert.equal(fieldPosition(rotation, 0), 0.5);
  assert.equal(zeroPosition(rotation), 0.5);
  assert.equal(zeroPosition(field("blur")), null);
  assert.equal(fieldParse("off"), 0);
  assert.equal(fieldParse("-3"), -3);
  assert.equal(fieldParse("x"), null);
});

test("the count of conditions on", () => {
  const read = decodeChecks(checks)!;
  assert.equal(conditionCount(read.conditions), "1 on");
  assert.equal(conditionCount({ ...read.conditions, blur: 0 }), "");
});

test("every state has a word and none promises a scan", () => {
  assert.deepEqual(Object.values(STATE_WORD).sort(), ["Failed", "Not available", "Not run", "Passed", "Warning"]);
  const source = readFileSync(new URL("../src/components/panel/QrChecksGroup.tsx", import.meta.url), "utf8");
  const words = readFileSync(new URL("../src/lib/qrChecks.ts", import.meta.url), "utf8");
  for (const text of [source, words]) {
    assert.doesNotMatch(text, /guaranteed|scans everywhere|100 %|verified/i);
  }
});

test("every condition is a Value field, which answers the wheel by useSliderWheel", () => {
  const source = readFileSync(new URL("../src/components/panel/QrChecksGroup.tsx", import.meta.url), "utf8");
  // one ValueField per entry of CONDITION_FIELDS, drawn by one map; no slider role of its own
  assert.equal((source.match(/<ValueField/g) ?? []).length, 1);
  assert.match(source, /CONDITION_FIELDS\.map\(/);
  assert.doesNotMatch(source, /role="(slider|spinbutton)"/);
  const valueField = readFileSync(new URL("../src/components/panel/ValueField.tsx", import.meta.url), "utf8");
  assert.match(valueField, /role="spinbutton"/);
  assert.match(valueField, /useSliderWheel\(/);
});
