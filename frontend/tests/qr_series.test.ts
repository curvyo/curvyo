// `specs/0170-qr-studio` slice 5 (UX notes section 16): the Data and Layout groups' data, the arithmetic
// of their Value fields, and the guards: the Value fields answer the wheel (`ValueField` calls
// `useSliderWheel`), the Counter's Number fields and the read-only fields have none.

import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { decodeGeneratedView } from "../src/lib/generatedView.ts";
import {
  COLUMNS,
  LABEL_SIZE,
  PITCH,
  decodeSeries,
  isSeries,
  numberAt,
  numberText,
  parseCounterNumber,
  parseNumber,
  placeholderOf,
  positionOfNumber,
  stepNumber,
} from "../src/lib/qrSeries.ts";

const series = {
  source: "table",
  date: "2026-12-24",
  counter: { start: 1, end: 100, step: 1, digits: 0, prefix: "", suffix: "", line: "100 codes: 1 to 100", error: null },
  table: { name: "lampen.csv", missing: false, rows: 100, columns: [{ name: "product", sample: "Lampe" }], delimiter: "semicolon-separated" },
  names: ["serial", "date", "product"],
  template_problems: [{ key: "text_text", entry: null, sentence: "Unknown placeholder {prodcut}." }],
  summary: {
    rows: 100,
    ok: 98,
    all_ok: false,
    text: "98 of 100 rows OK, 2 with errors.",
    problems: [{ row: 51, text: "Row 51, Text: too long" }],
    more: 1,
    short_rows: [],
    duplicates: null,
    versions: "Rows need QR versions 3 to 5.",
  },
  blocked: "2 rows cannot be encoded: 51, 81. Fix or remove them.",
  size: { rule: "largest", line: "All codes 37.0 mm (version 5).", width: 37 },
  layout: { columns: 10, rows: 10, pitch_x: 42, pitch_y: 42, pitch_x_auto: true, pitch_y_auto: false, label: null, fit_warning: "Only 48 of 100 codes fit on the page." },
  preview: { cells: [{ row: 1, error: false, d: "M0 0h1v1z", width: 21, height: 21, payload: { text: "Lampe" } }], shown: null, count: 100 },
};

test("the series of the panel is read, and anything else is no series", () => {
  const read = decodeSeries(series)!;
  assert.equal(read.source, "table");
  assert.equal(read.summary?.text, "98 of 100 rows OK, 2 with errors.");
  assert.equal(read.layout?.pitchXAuto, true);
  assert.equal(read.layout?.fitWarning, "Only 48 of 100 codes fit on the page.");
  assert.equal(read.preview?.cells[0].row, 1);
  assert.equal(read.templateProblems[0].sentence, "Unknown placeholder {prodcut}.");
  assert.equal(decodeSeries(null), null);
  assert.equal(decodeSeries({ source: "nonsense" }), null);
  assert.equal(isSeries(read), true);
  assert.equal(isSeries(decodeSeries({ source: "none" })), false);
  const view = decodeGeneratedView(JSON.stringify({ label: "QR code", known: true, rows: [], series }));
  assert.equal(view?.series?.names.length, 3);
  assert.equal(decodeGeneratedView(JSON.stringify({ label: "Gear", known: true, rows: [] }))?.series, null);
});

test("the Value fields map a position along the track to a number on their grid", () => {
  assert.equal(numberAt(COLUMNS, 0), 1);
  assert.equal(numberAt(COLUMNS, 1), 100);
  assert.equal(numberAt(COLUMNS, 0.5), 51);
  assert.equal(numberAt(LABEL_SIZE, 0, "normal"), 0.5);
  assert.equal(positionOfNumber(PITCH, 1), 0);
  assert.equal(positionOfNumber(PITCH, 200), 1);
  assert.equal(stepNumber(COLUMNS, 10, 3), 13);
  assert.equal(stepNumber(COLUMNS, 10, 1, "coarse"), 20);
  assert.equal(stepNumber(COLUMNS, 999, 5), 1000, "a typed value may go to the typed maximum");
  assert.equal(stepNumber(COLUMNS, 1, -1), 1);
  assert.equal(stepNumber(LABEL_SIZE, 3, 1, "fine"), 3.05);
  assert.equal(numberText(PITCH, 42.0), "42");
  assert.equal(numberText(PITCH, 42.5), "42.5");
});

test("a typed value must be a number inside the typed range", () => {
  assert.equal(parseNumber(COLUMNS, "7"), 7);
  assert.equal(parseNumber(COLUMNS, "1000"), 1000);
  assert.equal(parseNumber(COLUMNS, "1001"), null);
  assert.equal(parseNumber(COLUMNS, "0"), null);
  assert.equal(parseNumber(PITCH, "12,5"), 12.5);
  assert.equal(parseNumber(PITCH, ""), null);
  assert.equal(parseNumber(PITCH, "abc"), null);
});

test("the Counter fields take integers within plus or minus 10^15", () => {
  assert.equal(parseCounterNumber("-7"), -7);
  assert.equal(parseCounterNumber(" 42 "), 42);
  assert.equal(parseCounterNumber("1e3"), null);
  assert.equal(parseCounterNumber("3.5"), null);
  assert.equal(parseCounterNumber("1000000000000001"), null);
  assert.equal(parseCounterNumber("1000000000000000"), 1e15);
});

test("a column pick writes the name in braces", () => {
  assert.equal(placeholderOf("product"), "{product}");
  assert.equal(placeholderOf("serial"), "{serial}");
});

test("Columns, Pitch and the label size are Value fields with the wheel; Rows and the Counter are not", () => {
  const text = readFileSync(new URL("../src/components/panel/QrSeriesGroups.tsx", import.meta.url), "utf8");
  // Every SeriesValue is a ValueField, which calls useSliderWheel itself.
  assert.equal((text.match(/<SeriesValue\b/g) ?? []).length, 4, "Columns, Pitch x, Pitch y and the label Size");
  const value = readFileSync(new URL("../src/components/panel/ValueField.tsx", import.meta.url), "utf8");
  assert.ok(/useSliderWheel\(/.test(value));
  // No slider role of its own here, so no wheel without a Value field: the Counter fields and Rows are Number fields.
  assert.ok(!/role="(slider|spinbutton)"/.test(text));
  assert.ok(/function ReadOnlyNumber[\s\S]*aria-readonly="true"/.test(text), "Rows is read-only");
  assert.ok(/function CounterField[\s\S]*NumberField/.test(text), "the Counter fields are plain Number fields");
  // Rows has no drag and no wheel: it is no ValueField.
  assert.ok(!/<ReadOnlyNumber[^>]*ValueField/.test(text));
});
