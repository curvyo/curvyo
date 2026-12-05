// Run with `npm test`. What the Calendar form writes with an edit (`specs/0170-qr-studio` criterion 36):
// the field first, then the zone name and the two offsets, in one `set_generated_values` call. The core
// reads the typed dates; these tests give it as a function.

import assert from "node:assert/strict";
import { test } from "node:test";

import { CALENDAR_KEYS, calendarPairs, type Normalise } from "../src/lib/qrCalendar.ts";

/** The core's reading of the forms these tests type. */
const normalise: Normalise = (kind, text) => {
  if (kind === "date") {
    const german = /^(\d{2})\.(\d{2})\.(\d{4})$/.exec(text);
    if (german) {
      return `${german[3]}-${german[2]}-${german[1]}`;
    }
    return /^\d{4}-\d{2}-\d{2}$/.test(text) ? text : null;
  }
  return /^\d{2}:\d{2}$/.test(text) ? text : null;
};

const event = {
  calendar_zone: "local",
  calendar_zone_name: "Europe/Berlin",
  calendar_all_day: false,
  calendar_fold: "ask",
  calendar_start_date: "2026-07-01",
  calendar_start_time: "12:00",
  calendar_end_date: "",
  calendar_end_time: "",
};

test("a time edit writes the field first and then the zone's offsets in the same call", () => {
  const pairs = calendarPairs("calendar_start_time", "13:00", event, normalise, "Asia/Tokyo");
  assert.deepEqual(pairs[0], ["calendar_start_time", "13:00"]);
  assert.deepEqual(pairs.slice(1), [
    ["calendar_start_offset", "+02:00"],
    ["calendar_end_offset", ""],
    ["calendar_ambiguous", false],
  ]);
});

test("the zone stored with the event is kept: an edit on another computer never moves the event", () => {
  const pairs = calendarPairs("calendar_start_time", "13:00", event, normalise, "Asia/Tokyo");
  assert.equal(pairs.some(([key]) => key === "calendar_zone_name"), false);
  assert.equal(pairs.find(([key]) => key === "calendar_start_offset")?.[1], "+02:00");
});

test("only a fresh pick of This computer, or the first edit, reads the machine's zone", () => {
  const picked = calendarPairs("calendar_zone", "local", { ...event, calendar_zone: "utc" }, normalise, "Asia/Tokyo");
  assert.deepEqual(picked.find(([key]) => key === "calendar_zone_name"), ["calendar_zone_name", "Asia/Tokyo"]);
  assert.equal(picked.find(([key]) => key === "calendar_start_offset")?.[1], "+09:00");
  const first = calendarPairs("calendar_start_time", "13:00", { ...event, calendar_zone_name: "" }, normalise, "Asia/Tokyo");
  assert.deepEqual(first.find(([key]) => key === "calendar_zone_name"), ["calendar_zone_name", "Asia/Tokyo"]);
});

test("a typed date the core reads is converted with the zone, a date it cannot read gives no offset", () => {
  const typed = calendarPairs("calendar_start_date", "24.12.2026", event, normalise, "UTC");
  assert.equal(typed.find(([key]) => key === "calendar_start_offset")?.[1], "+01:00");
  const bad = calendarPairs("calendar_start_date", "tomorrow", event, normalise, "UTC");
  assert.equal(bad.find(([key]) => key === "calendar_start_offset")?.[1], "");
});

test("the skipped hour and the repeated hour are written for the core to refuse until the maker chooses", () => {
  const skipped = calendarPairs("calendar_start_date", "2026-03-29", { ...event, calendar_start_time: "02:30" }, normalise, "UTC");
  assert.equal(skipped.find(([key]) => key === "calendar_start_offset")?.[1], "skipped");
  const base = { ...event, calendar_start_date: "2026-10-25", calendar_start_time: "02:30" };
  const repeated = calendarPairs("calendar_start_time", "02:30", base, normalise, "UTC");
  assert.equal(repeated.find(([key]) => key === "calendar_start_offset")?.[1], "ambiguous");
  assert.equal(repeated.find(([key]) => key === "calendar_ambiguous")?.[1], true);
  const before = calendarPairs("calendar_fold", "before", base, normalise, "UTC");
  assert.deepEqual(before[0], ["calendar_fold", "before"]);
  assert.equal(before.find(([key]) => key === "calendar_start_offset")?.[1], "+02:00");
  assert.equal(before.find(([key]) => key === "calendar_ambiguous")?.[1], true, "the choice stays visible");
  const after = calendarPairs("calendar_fold", "after", base, normalise, "UTC");
  assert.equal(after.find(([key]) => key === "calendar_start_offset")?.[1], "+01:00");
});

test("an end with a time and no date is read on the start's date; UTC, floating and all-day need no offset", () => {
  const withEnd = calendarPairs("calendar_end_time", "13:30", event, normalise, "UTC");
  assert.equal(withEnd.find(([key]) => key === "calendar_end_offset")?.[1], "+02:00");
  for (const state of [{ calendar_zone: "utc" }, { calendar_zone: "floating" }, { calendar_all_day: true }]) {
    const pairs = calendarPairs("calendar_start_time", "13:00", { ...event, ...state }, normalise, "UTC");
    assert.equal(pairs.find(([key]) => key === "calendar_start_offset")?.[1], "");
    assert.equal(pairs.find(([key]) => key === "calendar_ambiguous")?.[1], false);
  }
});

test("exactly the fields that change what a time means recompute the offsets", () => {
  assert.deepEqual([...CALENDAR_KEYS].sort(), [
    "calendar_all_day",
    "calendar_end_date",
    "calendar_end_time",
    "calendar_fold",
    "calendar_start_date",
    "calendar_start_time",
    "calendar_zone",
  ]);
});
