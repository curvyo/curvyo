// The UTC offset of a time zone at a wall-clock time (`specs/0170-qr-studio` criterion 36, ADR 0108
// Q8): the core has no time zone database, so the shell asks `Intl` once, at the edit, and stores the
// answer in the code. Pure functions of a zone name, a date and a time: they never read the clock or
// the machine's zone (the caller names the zone), so a test with a fixed zone gives the same answer
// everywhere.

/** What a wall-clock time means in a zone: one offset (`+01:00`), two (a repeated hour, the clocks went
 * back) or none (a skipped hour, the clocks went forward). */
export type ZoneTime = { kind: "offset"; text: string } | { kind: "ambiguous"; before: string; after: string } | { kind: "skipped" };

const formatters = new Map<string, Intl.DateTimeFormat>();

function formatterFor(zone: string): Intl.DateTimeFormat {
  let found = formatters.get(zone);
  if (!found) {
    found = new Intl.DateTimeFormat("en-US", {
      timeZone: zone,
      hourCycle: "h23",
      year: "numeric",
      month: "numeric",
      day: "numeric",
      hour: "numeric",
      minute: "numeric",
      second: "numeric",
    });
    formatters.set(zone, found);
  }
  return found;
}

/** The offset of `zone` at the instant `utcMs`, in minutes east of UTC. */
export function offsetMinutesAt(zone: string, utcMs: number): number {
  const parts = formatterFor(zone).formatToParts(new Date(utcMs));
  const part = (type: string) => Number(parts.find((p) => p.type === type)?.value ?? "0");
  const wall = Date.UTC(part("year"), part("month") - 1, part("day"), part("hour"), part("minute"), part("second"));
  return Math.round((wall - Math.floor(utcMs / 1000) * 1000) / 60000);
}

/** `+01:00`, `-05:00`, `+05:30`. */
export function formatOffset(minutes: number): string {
  const sign = minutes < 0 ? "-" : "+";
  const abs = Math.abs(minutes);
  return `${sign}${String(Math.floor(abs / 60)).padStart(2, "0")}:${String(abs % 60).padStart(2, "0")}`;
}

/** The meaning of `date` (`YYYY-MM-DD`) and `time` (`HH:MM`) read on the wall clock of `zone`, `null` for a
 * date or time that is not in those forms. */
export function zoneTime(zone: string, date: string, time: string): ZoneTime | null {
  const d = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date);
  const t = /^(\d{2}):(\d{2})$/.exec(time);
  if (!d || !t) {
    return null;
  }
  const wall = Date.UTC(Number(d[1]), Number(d[2]) - 1, Number(d[3]), Number(t[1]), Number(t[2]));
  const day = 86_400_000;
  const candidates = [...new Set([offsetMinutesAt(zone, wall - day), offsetMinutesAt(zone, wall + day)])];
  // An offset is the answer when the instant it gives has that very offset.
  const valid = candidates.filter((offset) => offsetMinutesAt(zone, wall - offset * 60_000) === offset);
  if (valid.length === 0) {
    return { kind: "skipped" };
  }
  if (valid.length === 1) {
    return { kind: "offset", text: formatOffset(valid[0]) };
  }
  // The earlier instant (the larger offset) is "before" the change.
  const sorted = [...valid].sort((a, b) => b - a);
  return { kind: "ambiguous", before: formatOffset(sorted[0]), after: formatOffset(sorted[sorted.length - 1]) };
}

/** The word the stored offset key holds for a wall-clock time and the maker's choice (`ask`, `before`,
 * `after`): the offset, or `ambiguous` or `skipped` for the core to refuse, `""` when there is nothing to
 * read yet. */
export function offsetWord(found: ZoneTime | null, fold: string): string {
  if (found === null) {
    return "";
  }
  switch (found.kind) {
    case "offset":
      return found.text;
    case "skipped":
      return "skipped";
    case "ambiguous":
      return fold === "before" ? found.before : fold === "after" ? found.after : "ambiguous";
  }
}

/** The IANA name of this computer's zone, `UTC` when the browser does not say. */
export function machineZone(): string {
  return new Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
}
