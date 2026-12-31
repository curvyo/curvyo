/**
 * The Machine pane's Settings tab (`specs/3q0n-machine-setup-and-jog` slice 1, UX notes section 1):
 * the session's view of the table as the panel reads it, the cause a button is greyed for, the
 * failure lines of the host's answers and the words of the footer. Pure, so it is tested without
 * a window; the rules (catalogue, tolerance, rows to write) are the session's.
 */
import type { LinkEntry } from "./connectorLink.ts";
import { withoutMotion } from "./machineControls.ts";

/** One row of the table, as `machine_settings_view_json` sends it. */
export interface SettingRow {
  key: string;
  name: string;
  kind: "number" | "switch" | "mask" | "raw" | "text";
  value: string;
  unit: string;
  was: string | null;
  changed: boolean;
  invalid: boolean;
  unknown: boolean;
  editable: boolean;
  axes: number;
  /** The connector holds a lock on it (`specs/3q0n` slice 2): plain text and the lock glyph. */
  locked: boolean;
  /** The glyph's accessible name and tooltip: who locked it and when. */
  lock: string | null;
  /** "not written" or "locked, not changed" beside `$n`. */
  note:
    | "not written"
    | "locked, not changed"
    | "twice in the file"
    | "over several lines"
    | "has a checksum"
    | "inside an if or while"
    | "after restart"
    | "after reset"
    | null;
  /** The key as its file writes it (`M92 X`), the secondary text of a file source's row. */
  code?: string | null;
  /** A line of detail under the row (a Duet parameter another file sets again). */
  detail?: string | null;
}

export interface SettingGroup {
  name: string;
  rows: SettingRow[];
  changed: number;
  locked: number;
}

export interface SettingsControl {
  enabled: boolean;
  cause: string | null;
  busy: boolean;
}

/** The Program group of a laser or CNC machine (slice 3, UX 4): the header and footer lines, one
 * per line break, with the warning sentences of each field. Profile data, not a setting. */
export interface ProgramView {
  header: string;
  footer: string;
  header_flags: string[];
  footer_flags: string[];
  /** An owner on a machine of their own edits; a member and a built-in only read. */
  editable: boolean;
  /** Why the fields are read-only while the connector holds them: the block of 2.3, a config of
   * a newer format, or a member (the fields' description). */
  locked?: string;
}

/** A typed Program field held to the limits (50 lines, 255 characters per line). */
export interface ProgramLimit {
  text: string;
  /** The sentence under the field when something was cut off. */
  cut: string | null;
  max_lines: number;
  max_chars: number;
}

/** The two fields' key, label and the sentence of the empty read-only value (UX 4.2, 4.4). */
export const PROGRAM_FIELDS = [
  { key: "program_header", label: "Header lines" },
  { key: "program_footer", label: "Footer lines" },
] as const;

/** The count after the group's heading: the word marks that these live in Curvyo, not in the
 * controller (UX 4.1). */
export function programCount(word = "Curvyo"): string {
  return `${word} · ${PROGRAM_FIELDS.length}`;
}

/** The text area's height in lines: 2 lines, grows to 8, then scrolls (UX 4.2). */
export function programRows(text: string): number {
  return Math.min(8, Math.max(2, text.split("\n").length));
}

/** The session's answer to a typed field; `null` for anything else. */
export function decodeProgramLimit(text: string): ProgramLimit | null {
  try {
    const parsed = JSON.parse(text) as ProgramLimit | null;
    return parsed !== null && typeof parsed === "object" && typeof parsed.text === "string" ? parsed : null;
  } catch {
    return null;
  }
}

/** Where a table is from: the `$` table, or a file (slices 10a to 10c). */
export type SettingsSourceName = "grbl" | "linuxcnc_ini" | "smoothie_config" | "duet_config_g";

/** The diff of a file source in place of the table (slice 10a, UX 19.4). */
export interface ReviewView {
  name: string;
  diff: string;
  /** A per-key source (Smoothieware) shows these instead of the diff. */
  keys?: { key: string; from: string; to: string }[];
  backup: string;
  count: number;
  confirm: SettingsControl;
}

export interface SettingsView {
  not_read: boolean;
  member: boolean;
  groups: SettingGroup[];
  bar: { read: SettingsControl; write: SettingsControl | null; write_count: number; load: boolean; save: SettingsControl };
  footer: { read_at_ms: number | null; answered: number; changed: number; locked: number };
  failure: string | null;
  /** The lock line under the bar, an owner's, `null` when nothing is locked. */
  lock_line: string | null;
  /** The Program group; `null` for a machine of another family. */
  program: ProgramView | null;
  /** Where the table is from; absent from an older session. */
  source?: SettingsSourceName;
  /** A quiet cause line (a file source without rows). */
  info?: string | null;
  /** The diff standing in place of the table, when open. */
  review?: ReviewView | null;
  /** "Takes effect after LinuxCNC restarts" (a reset, a restart) once a row was written. */
  restart_line?: string | null;
}

/** The lines of a unified diff with the kind of each, for drawing: `+`, `-`, a hunk header or context. */
export function diffLines(diff: string): { kind: "add" | "del" | "hunk" | "file" | "context"; text: string }[] {
  return diff
    .split("\n")
    .filter((line, i, all) => !(line === "" && i === all.length - 1))
    .map((text) => {
      if (text.startsWith("+++") || text.startsWith("---")) return { kind: "file" as const, text };
      if (text.startsWith("@@")) return { kind: "hunk" as const, text };
      if (text.startsWith("+")) return { kind: "add" as const, text };
      if (text.startsWith("-")) return { kind: "del" as const, text };
      return { kind: "context" as const, text };
    });
}

/** The host's answer to `connector_write_settings`. */
export type WriteAnswer =
  | {
      kind: "written";
      results: { key: string; result: string; text?: string }[];
      table: Record<string, string>;
      file?: SettingsFileText | null;
    }
  | { kind: "notAvailable"; why: "kind" | "oldConnector" | "maintenance" }
  | { kind: "refused"; message: string }
  | { kind: "ownerRequired"; message: string }
  | { kind: "failed"; message: string };

/** The host's answer to `connector_read_settings`, with the table. */
export interface SettingsFileText {
  path: string;
  text: string;
  hash: string;
}

export type SettingsReadAnswer =
  | {
      kind: "read";
      settings: unknown;
      table?: Record<string, string>;
      source?: SettingsSourceName;
      file?: SettingsFileText | null;
      cause?: string | null;
      notes?: { key: string; text: string }[];
      locks?: { key: string; by?: string | null; at?: string | null }[];
    }
  | { kind: "notAvailable"; why: "kind" | "oldConnector" | "maintenance" }
  | { kind: "refused"; message: string }
  | { kind: "failed"; message: string };

/** The session's JSON as a view; `null` for anything else. */
export function decodeSettingsView(text: string): SettingsView | null {
  try {
    const parsed = JSON.parse(text) as SettingsView | null;
    return parsed !== null && typeof parsed === "object" && Array.isArray(parsed.groups) ? parsed : null;
  } catch {
    return null;
  }
}

/** Why the link cannot be used for settings, `null` when it can: the words of `0174` (UX 1.2). The
 * job machine's own states are the session's. */
export function linkCause(entry: LinkEntry, inTheApp: boolean): string | null {
  if (!inTheApp) return "Not available in the browser";
  if (entry.link === "not_paired" || entry.link === "no_longer_paired") return "Not paired";
  if (entry.link === "key_changed" || entry.readError !== null || entry.lost) return "Connection lost";
  const controller = entry.controller;
  if (controller === null) return "No controller found";
  if (controller.dialect !== undefined && controller.dialect !== "gcode") return "Not available for this controller";
  if (controller.name !== "GRBL") return "Not available for this controller";
  return null;
}

/** The link the session needs for its enabling: the cause, the state name, the role and `machine`,
 * the machine's name on a connector with several. */
export function linkJson(entry: LinkEntry, inTheApp: boolean, machine: string | null = null): string {
  return JSON.stringify({
    cause: linkCause(entry, inTheApp),
    state: entry.status?.state.name ?? null,
    // An unknown role (the browser, no pairing yet, before the first status) keeps the owner's
    // layout, with Read and Write greyed by their cause; a member is told by the connector.
    owner: entry.session?.role !== "Member",
    connector: entry.paired?.connectorName ?? null,
    ...(machine === null ? {} : { machine }),
    // Only the Settings tab is built for a machine Curvyo does not move (`specs/bkdk` UX 1.2, 8.2).
    ...(withoutMotion(entry) !== null ? { settings_only: true } : {}),
  });
}

/** The failure line of a read that did not read (the table keeps its last values). */
export function readFailure(answer: SettingsReadAnswer): string | null {
  switch (answer.kind) {
    case "refused":
      return `Read failed: ${answer.message.replace(/^Settings are not read now: /, "").replace(/\.$/, "")}.`;
    case "failed":
      return "Read failed: no answer from the controller.";
    case "notAvailable":
      return answer.why === "oldConnector" ? "Read failed: the connector is too old." : "Read failed: not available for this controller.";
    case "read":
      return null;
  }
}

/** The failure line of a write that did not run at all; a refused row comes with the results. */
export function writeFailure(answer: WriteAnswer): string | null {
  switch (answer.kind) {
    case "refused":
      return `Write failed: ${answer.message.replace(/^Settings are not written now: /, "").replace(/\.$/, "")}.`;
    case "ownerRequired":
      return "Only an owner changes machine settings.";
    case "failed":
      return "Write failed: no answer from the controller.";
    case "notAvailable":
      return answer.why === "oldConnector" ? "Write failed: the connector is too old." : "Write failed: not available for this controller.";
    case "written":
      return null;
  }
}

/** `14:05` of a Unix time in milliseconds, in the viewer's time zone. */
export function clockText(ms: number): string {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** "Read at 14:05 · 74 settings · 2 changed" (UX 1.1); "Not read" before the first read. */
export function footerText(view: SettingsView, cause: string | null): string {
  const parts: string[] = [];
  if (view.footer.read_at_ms === null) {
    parts.push("Not read");
  } else {
    parts.push(`Read at ${clockText(view.footer.read_at_ms)}`);
    parts.push(`${view.footer.answered} settings`);
  }
  if (view.footer.locked > 0) parts.push(`${view.footer.locked} locked`);
  if (view.footer.changed > 0) parts.push(`${view.footer.changed} changed`);
  if (cause !== null && view.bar.read.cause === cause) parts.push(cause);
  return parts.join(" · ");
}

/** The count after a group's name: "6", "6 · 2 locked", "8 · 3 locked · 1 changed" (UX 1.3, 3.1). */
export function groupCount(group: SettingGroup): string {
  const parts = [String(group.rows.length)];
  if (group.locked > 0) parts.push(`${group.locked} locked`);
  if (group.changed > 0) parts.push(`${group.changed} changed`);
  return parts.join(" · ");
}

/** The name of the revert press: a locked row only drops its pending change (UX 3.3). */
export function revertName(row: SettingRow): string {
  if (row.locked) return `Drop the change of ${row.name}`;
  const was = row.was === null ? "not listed" : `${groupedValue(row.was)}${row.unit ? ` ${row.unit}` : ""}`;
  return `Revert ${row.name} to ${was}`;
}

/** A number with the thousands grouped and the controller's decimals kept: `20040.000` is
 * `20,040.000`; anything that is no plain number stays as it is. */
export function groupedValue(value: string): string {
  const match = /^(-?)(\d+)(\.\d+)?$/.exec(value);
  if (!match) return value;
  const whole = match[2].replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return `${match[1]}${whole}${match[3] ?? ""}`;
}

/** The value as the field shows it: grouped, with its unit as the field's suffix. */
export function fieldText(row: SettingRow): string {
  return row.kind === "number" ? groupedValue(row.value) : row.value;
}

/** "Changed, was 8,000 mm/min" (UX 1.6). */
export function changedText(row: SettingRow): string {
  const was = row.was === null ? "not listed" : `${groupedValue(row.was)}${row.unit ? ` ${row.unit}` : ""}`;
  return `Changed, was ${was}`;
}

/** The word a switch shows: its value. */
export function switchWord(row: SettingRow): "On" | "Off" {
  return Number(row.value) !== 0 ? "On" : "Off";
}

/** The axis letters of a mask's cells. */
export const AXIS_LETTERS = ["X", "Y", "Z", "A", "B", "C"] as const;

/** A member's mask: "Inverted: X, Y" or "Inverted: none" (UX 1.7). */
export function maskWords(row: SettingRow): string {
  const bits = Number(row.value);
  const names = AXIS_LETTERS.slice(0, row.axes).filter((_, i) => (bits & (1 << i)) !== 0);
  return names.length === 0 ? "Inverted: none" : `Inverted: ${names.join(", ")}`;
}

/** The plain text of a member's (or any non-editable) value. */
export function plainText(row: SettingRow): string {
  if (row.unknown) return "Unknown";
  if (row.kind === "switch") return switchWord(row);
  if (row.kind === "mask") return maskWords(row);
  return row.unit ? `${fieldText(row)} ${row.unit}` : fieldText(row);
}

/** The suggested name of a saved file: "<profile name> settings.txt". */
export function fileName(profileName: string): string {
  const clean = profileName.replace(/[\\/:*?"<>|]+/g, " ").trim();
  return `${clean === "" ? "Machine" : clean} settings.txt`;
}
