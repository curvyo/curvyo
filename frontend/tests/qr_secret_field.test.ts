// Run with `npm test`. The password of a Wi-Fi code and what the Encoded content shows of it
// (`specs/0170-qr-studio` slice 2, criterion 15, UX notes 3.4), the preset default of a secret
// (criterion 11b) and the source rules of the new rows (no native title, no slider or value field).

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { decodePresetRow } from "../src/lib/generatorPresetsView.ts";
import { shownPayload, showName } from "../src/lib/qrSecret.ts";

const MASKED = "WIFI:T:WPA;S:Cafe Bar;P:\u2022\u2022\u2022\u2022\u2022\u2022\u2022\u2022;;";
const REAL = "WIFI:T:WPA;S:Cafe Bar;P:hunter2hunter2;;";

test("the Encoded content hides the password until Show, and shows the payload when there is nothing to hide", () => {
  assert.equal(shownPayload(REAL, MASKED, false), MASKED);
  assert.equal(shownPayload(REAL, MASKED, true), REAL);
  assert.equal(shownPayload("geo:1,2", null, false), "geo:1,2");
  assert.ok(!MASKED.includes("hunter"));
});

test("the Show button names its action (the storage line is removed, review of #574)", () => {
  assert.equal(showName(false), "Show password");
  assert.equal(showName(true), "Hide password");
});

test("the preset row of a secret starts without the content; a row without the flag keeps it", () => {
  const row = (extra: Record<string, unknown>) =>
    decodePresetRow(
      JSON.stringify({
        kind: "curvyo.codes/qr",
        label: "Custom",
        applied: null,
        content: true,
        rows: [],
        empty: "No QR code presets yet.",
        list_name: "QR code presets",
        ...extra,
      }),
    );
  assert.equal(row({ keep_default: false })?.keepDefault, false);
  assert.equal(row({ keep_default: true })?.keepDefault, true);
  assert.equal(row({})?.keepDefault, true);
});

const FILES = [
  "components/panel/QrContentGroup.tsx",
  "components/panel/QrEntriesRow.tsx",
  "components/panel/GeneratorTextField.tsx",
];

test("the password field is a password input until Show, and Show is a pressed icon button with a tooltip", () => {
  const field = readFileSync(new URL("../src/components/panel/GeneratorTextField.tsx", import.meta.url), "utf8");
  assert.match(field, /type=\{secret && !secret\.shown \? "password" : "text"\}/);
  assert.match(field, /aria-pressed=\{secret\.shown\}/);
  assert.match(field, /<Tooltip side="left" content=\{showName\(secret\.shown\)\}>/);
});

test("the new rows draw no slider or value field, and no native title", () => {
  for (const file of FILES) {
    const text = readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");
    assert.ok(!/role="(slider|spinbutton)"/.test(text), `${file} draws a slider`);
    assert.ok(!/<ValueField|<NumberField/.test(text), `${file} draws a value field`);
    assert.ok(!/\stitle=/.test(text), `${file} sets a native title`);
  }
});

test("a coordinate or an amount is a text field, so the wheel cannot change it by accident", () => {
  const group = readFileSync(new URL("../src/components/panel/QrContentGroup.tsx", import.meta.url), "utf8");
  assert.ok(!/useSliderWheel/.test(group), "no slider here, so no wheel hook to attach");
  assert.match(group, /<GeneratorTextField/);
});
