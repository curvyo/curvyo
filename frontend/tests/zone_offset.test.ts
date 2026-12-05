// Run with `npm test`. The UTC offset of a wall-clock time in a fixed zone (`specs/0170-qr-studio`
// criterion 36, ADR 0108 Q8). Every case names its zone and date: no test reads this computer's zone or
// the clock.

import assert from "node:assert/strict";
import { test } from "node:test";

import { formatOffset, offsetMinutesAt, offsetWord, zoneTime } from "../src/lib/zoneOffset.ts";

test("offsets are written with a sign, two digits and a colon, half hours included", () => {
  assert.equal(formatOffset(60), "+01:00");
  assert.equal(formatOffset(-300), "-05:00");
  assert.equal(formatOffset(330), "+05:30");
  assert.equal(formatOffset(0), "+00:00");
  assert.equal(formatOffset(-570), "-09:30");
});

test("a zone has its summer and its winter offset", () => {
  assert.deepEqual(zoneTime("Europe/Berlin", "2026-07-01", "12:00"), { kind: "offset", text: "+02:00" });
  assert.deepEqual(zoneTime("Europe/Berlin", "2026-01-15", "12:00"), { kind: "offset", text: "+01:00" });
  assert.deepEqual(zoneTime("America/New_York", "2026-01-15", "20:00"), { kind: "offset", text: "-05:00" });
  assert.deepEqual(zoneTime("Asia/Kolkata", "2026-06-01", "00:10"), { kind: "offset", text: "+05:30" });
  assert.deepEqual(zoneTime("UTC", "2026-06-01", "00:10"), { kind: "offset", text: "+00:00" });
});

test("both sides of the Berlin change in March: before, the skipped hour, after", () => {
  // 2026-03-29: at 02:00 the clocks go to 03:00.
  assert.deepEqual(zoneTime("Europe/Berlin", "2026-03-29", "01:59"), { kind: "offset", text: "+01:00" });
  assert.deepEqual(zoneTime("Europe/Berlin", "2026-03-29", "02:00"), { kind: "skipped" });
  assert.deepEqual(zoneTime("Europe/Berlin", "2026-03-29", "02:30"), { kind: "skipped" });
  assert.deepEqual(zoneTime("Europe/Berlin", "2026-03-29", "03:00"), { kind: "offset", text: "+02:00" });
});

test("both sides of the Berlin change in October: before, the repeated hour, after", () => {
  // 2026-10-25: at 03:00 the clocks go back to 02:00.
  assert.deepEqual(zoneTime("Europe/Berlin", "2026-10-25", "01:59"), { kind: "offset", text: "+02:00" });
  assert.deepEqual(zoneTime("Europe/Berlin", "2026-10-25", "02:00"), { kind: "ambiguous", before: "+02:00", after: "+01:00" });
  assert.deepEqual(zoneTime("Europe/Berlin", "2026-10-25", "02:59"), { kind: "ambiguous", before: "+02:00", after: "+01:00" });
  assert.deepEqual(zoneTime("Europe/Berlin", "2026-10-25", "03:00"), { kind: "offset", text: "+01:00" });
});

test("New York has its own days for the same two cases", () => {
  assert.deepEqual(zoneTime("America/New_York", "2026-03-08", "02:30"), { kind: "skipped" });
  assert.deepEqual(zoneTime("America/New_York", "2026-11-01", "01:30"), { kind: "ambiguous", before: "-04:00", after: "-05:00" });
  assert.deepEqual(zoneTime("America/New_York", "2026-11-01", "02:30"), { kind: "offset", text: "-05:00" });
});

test("the offset of an instant is read from Intl, not from the machine's zone", () => {
  const instant = Date.UTC(2026, 6, 1, 10, 0);
  assert.equal(offsetMinutesAt("Europe/Berlin", instant), 120);
  assert.equal(offsetMinutesAt("Asia/Tokyo", instant), 540);
});

test("a date or time that is not in the written-back form is not read", () => {
  assert.equal(zoneTime("Europe/Berlin", "24.12.2026", "17:00"), null);
  assert.equal(zoneTime("Europe/Berlin", "2026-12-24", "5pm"), null);
});

test("the stored word follows the maker's choice for a repeated hour", () => {
  const repeated = zoneTime("Europe/Berlin", "2026-10-25", "02:30");
  assert.equal(offsetWord(repeated, "ask"), "ambiguous");
  assert.equal(offsetWord(repeated, "before"), "+02:00");
  assert.equal(offsetWord(repeated, "after"), "+01:00");
  assert.equal(offsetWord(zoneTime("Europe/Berlin", "2026-03-29", "02:30"), "before"), "skipped");
  assert.equal(offsetWord(zoneTime("Europe/Berlin", "2026-07-01", "12:00"), "ask"), "+02:00");
  assert.equal(offsetWord(null, "ask"), "");
});
