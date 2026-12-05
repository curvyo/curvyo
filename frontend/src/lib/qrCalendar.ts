// The Calendar form's one shell duty (`specs/0170-qr-studio` criterion 36, ADR 0108 Q8): when the maker
// edits a field that changes what an event's wall-clock time means (a date, a time, All day, the zone, the
// choice for a repeated hour), the zone's offsets for the start and the end are written in the same
// `set_generated_values` call, so every peer writes the same bytes. The core reads and normalises the
// typed dates and times (`normalise`); this file only asks `Intl` through `zoneTime`.

import type { RowValue } from "@/lib/generatedView";
import { offsetWord, zoneTime } from "./zoneOffset.ts";

/** The fields whose edit recomputes the offsets. */
export const CALENDAR_KEYS: ReadonlySet<string> = new Set([
  "calendar_start_date",
  "calendar_start_time",
  "calendar_end_date",
  "calendar_end_time",
  "calendar_all_day",
  "calendar_zone",
  "calendar_fold",
]);

/** Reads a typed date (`"date"`) or time (`"time"`) as the form writes it back, `null` when it reads as neither. */
export type Normalise = (kind: "date" | "time", text: string) => string | null;

function text(state: Record<string, RowValue>, key: string): string {
  const value = state[key];
  return typeof value === "string" ? value : "";
}

/** The pairs to write for an edit of `key` to `value`: the edit first (it names the undo step), then the
 * zone name, the two offsets and the repeated-hour flag. `current` is the form's values now; the zone name
 * stored with the event is kept for every later edit, only a fresh pick of This computer reads `machine`. */
export function calendarPairs(
  key: string,
  value: RowValue,
  current: Record<string, RowValue>,
  normalise: Normalise,
  machine: string,
): [string, unknown][] {
  const state: Record<string, RowValue> = { ...current, [key]: value };
  const pairs: [string, unknown][] = [[key, value]];
  const local = text(state, "calendar_zone") === "local";
  let zone = text(state, "calendar_zone_name");
  if (local && (zone === "" || key === "calendar_zone")) {
    zone = machine;
  }
  let start = "";
  let end = "";
  let ambiguous = false;
  if (local && state.calendar_all_day !== true) {
    const fold = text(state, "calendar_fold");
    const read = (dateKey: string, timeKey: string) => {
      const date = normalise("date", text(state, dateKey));
      // An empty end date means the start's date, as the core reads it.
      const day = date ?? (dateKey === "calendar_end_date" && text(state, dateKey).trim() === "" ? normalise("date", text(state, "calendar_start_date")) : null);
      const time = normalise("time", text(state, timeKey));
      return day && time ? zoneTime(zone, day, time) : null;
    };
    const first = read("calendar_start_date", "calendar_start_time");
    const last = read("calendar_end_date", "calendar_end_time");
    start = offsetWord(first, fold);
    end = offsetWord(last, fold);
    ambiguous = first?.kind === "ambiguous" || last?.kind === "ambiguous";
  }
  if (local && zone !== text(current, "calendar_zone_name")) {
    pairs.push(["calendar_zone_name", zone]);
  }
  pairs.push(["calendar_start_offset", start], ["calendar_end_offset", end], ["calendar_ambiguous", ambiguous]);
  return pairs;
}
