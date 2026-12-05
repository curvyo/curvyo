// The pure rules of the QR code's Content group (`specs/0170-qr-studio` UX notes sections 2, 3.1, 8
// and 9): the type picker's rows and groups, type-ahead, the byte readout, control pictures, the
// URL suggestion and which keys the form shows. Decisions (what a type reads, what a field
// means) are Rust's; this file only words and arranges what the session sends.

import type { GeneratedOption, GeneratedRow, QrContent, TextInputHint } from "@/lib/generatedView";

/** The Lucide glyph name of each content type (UX notes section 2); Raw text has its own. */
export const TYPE_SYMBOLS: Record<string, string> = {
  text: "Type",
  url: "Link",
  phone: "Phone",
  email: "Mail",
  sms: "MessageSquare",
  wifi: "Wifi",
  contact: "Contact",
  location: "MapPin",
  calendar: "CalendarDays",
  payment: "Landmark",
  crypto: "Coins",
  social: "AtSign",
  media: "Play",
  file: "FileText",
  product: "Package",
  smart_home: "House",
  json: "Braces",
  raw: "FileCode",
};

/** One row of the Type pick list. */
export interface TypeRow {
  id: string;
  name: string;
  /** The format, muted at the right (`tel:`). */
  detail: string;
  /** The caption of the group the row sits under, `""` when the list is not grouped. */
  group: string;
  /** The Lucide glyph name. */
  symbol: string;
}

/** The pick list rows of a Choice with groups and details (`ChoiceOption`). */
export function typeRows(options: GeneratedOption[]): TypeRow[] {
  return options.map((option) => ({
    id: option.id,
    name: option.label,
    detail: option.detail ?? "",
    group: option.group ?? "",
    symbol: TYPE_SYMBOLS[option.id] ?? "Type",
  }));
}

/** Rows in consecutive runs of one group; an ungrouped list is one run with no caption, so a
 * caller that passes no groups draws what it always drew. */
export function groupRuns<T extends { group?: string }>(rows: T[]): { caption: string; rows: T[] }[] {
  const runs: { caption: string; rows: T[] }[] = [];
  for (const row of rows) {
    const caption = row.group ?? "";
    const last = runs[runs.length - 1];
    if (last && last.caption === caption) {
      last.rows.push(row);
    } else {
      runs.push({ caption, rows: [row] });
    }
  }
  return runs;
}

/** The index to focus when a pick list opens: the chosen row, else the first (`-1` and `0` when
 * the list is empty). */
export function openingIndex(selected: boolean[]): number {
  const at = selected.indexOf(true);
  return at >= 0 ? at : 0;
}

/** First-letter type-ahead: the index of the next row after `from` whose name starts with `letter`
 * (case-insensitive), wrapping round; `from` itself when no row does. */
export function nextByLetter(names: string[], from: number, letter: string): number {
  if (letter.length !== 1 || names.length === 0) {
    return from;
  }
  const wanted = letter.toLowerCase();
  for (let step = 1; step <= names.length; step += 1) {
    const at = (from + step) % names.length;
    if (names[at].toLowerCase().startsWith(wanted)) {
      return at;
    }
  }
  return from;
}

/** Whether a key press is a printable letter for type-ahead (no modifier, one character). */
export function isTypeAheadKey(key: string, ctrl: boolean, alt: boolean, meta: boolean): boolean {
  return key.length === 1 && key !== " " && !ctrl && !alt && !meta;
}

/** What the Type button reads: the type's name, "Raw text" for a raw code, "Mixed" for codes of
 * different types. */
export function typeButtonLabel(options: GeneratedOption[], current: string, raw: boolean, mixed = false): string {
  if (mixed) {
    return "Mixed";
  }
  if (raw) {
    return "Raw text";
  }
  return options.find((option) => option.id === current)?.label ?? "Raw text";
}

/** The glyph name of the Type button. */
export function typeButtonSymbol(current: string, raw: boolean): string {
  return raw ? TYPE_SYMBOLS.raw : (TYPE_SYMBOLS[current] ?? TYPE_SYMBOLS.text);
}

/** "47 / 2331 bytes at M" (criterion 9: the unit the encoder uses, no thousands separator). */
export function byteReadout(readout: QrContent["readout"]): string {
  return `${readout.bytes} / ${readout.capacity} bytes at ${readout.level}`;
}

/** The payload does not fit the symbol at its level. */
export function isOver(readout: QrContent["readout"]): boolean {
  return readout.bytes > readout.capacity;
}

/** "Version 3, byte mode" (criterion 7), `""` while the payload fits no version. */
export function versionLine(readout: QrContent["readout"]): string {
  return readout.version === null ? "" : `Version ${readout.version}, byte mode`;
}

/** The control picture of a control character (`\n` is `␊`), the character itself otherwise. */
export function controlPicture(char: string): string {
  const code = char.codePointAt(0) ?? 0;
  if (code < 0x20) {
    return String.fromCodePoint(0x2400 + code);
  }
  return code === 0x7f ? "␡" : char;
}

/** The payload as runs of text and of control pictures, so the pictures can be drawn muted. A line
 * feed keeps its break after the picture, so the lines stay lines. */
export function payloadRuns(payload: string, showControls: boolean): { text: string; control: boolean }[] {
  if (!showControls) {
    return [{ text: payload, control: false }];
  }
  const runs: { text: string; control: boolean }[] = [];
  for (const char of payload) {
    const control = controlPicture(char) !== char;
    const text = control ? controlPicture(char) + (char === "\n" ? "\n" : "") : char;
    const last = runs[runs.length - 1];
    if (last && last.control === control && !control) {
      last.text += text;
    } else {
      runs.push({ text, control });
    }
  }
  return runs;
}

/** The lines of a payload, for the block's height: up to 12 show, then it scrolls inside. */
export const BLOCK_LINES = 12;

/** The number of lines the read-only block is high: the payload's, at most [`BLOCK_LINES`]. */
export function blockLines(payload: string): number {
  return Math.max(1, Math.min(BLOCK_LINES, payload.split("\n").length));
}

/** The words of the URL suggestion under Raw text (criterion 8). */
export function suggestionWords(suggestion: QrContent["suggestion"]): { line: string; button: string | null } | null {
  if (suggestion === "use_url") {
    return { line: "Looks like a URL.", button: "Use the URL type" };
  }
  if (suggestion === "url_changes") {
    return { line: "Looks like a URL. The URL type would change its bytes.", button: null };
  }
  return null;
}

/** The `inputmode` and alignment of a text field by its hint (UX notes section 3.1). */
export function inputTraits(hint: TextInputHint | undefined): {
  inputMode: "text" | "url" | "email" | "tel" | "decimal";
  rightAligned: boolean;
} {
  switch (hint) {
    case "url":
      return { inputMode: "url", rightAligned: false };
    case "email":
      return { inputMode: "email", rightAligned: false };
    case "phone":
      return { inputMode: "tel", rightAligned: false };
    case "decimal":
      return { inputMode: "decimal", rightAligned: true };
    default:
      return { inputMode: "text", rightAligned: false };
  }
}

/** The row of `rows` with `key`. */
export function rowOf(rows: GeneratedRow[], key: string): GeneratedRow | undefined {
  return rows.find((row) => row.key === key);
}

/** The group of the rows folded under More fields (the schema decides, as Advanced is folded). */
export const MORE_GROUP = "More fields";

/** The form rows of the code in the order of the Content group, without the type, the raw switch and
 * the payload, and without the rows under More fields. */
export function formRows(rows: GeneratedRow[]): GeneratedRow[] {
  return rows.filter(
    (row) =>
      row.group === "Content" &&
      row.key !== "content_type" &&
      row.key !== "content_raw" &&
      row.key !== "content",
  );
}

/** The rows under More fields that the current type shows. */
export function moreRows(rows: GeneratedRow[]): GeneratedRow[] {
  return rows.filter((row) => row.group === MORE_GROUP);
}

/** Whether a row holds something the maker filled in: text, or a list with an entry that has text. */
function isFilledRow(row: GeneratedRow): boolean {
  if (typeof row.value === "string") {
    return row.value.trim() !== "";
  }
  return Array.isArray(row.value) && row.value.some((entry) => Object.entries(entry).some(([key, text]) => key !== "type" && (text ?? "") !== ""));
}

/** How many of the rows hold something: the muted count beside "More fields" ("2 filled"), `""` for none. */
export function filledCount(rows: GeneratedRow[]): string {
  const filled = rows.filter(isFilledRow).length;
  return filled === 0 ? "" : `${filled} filled`;
}

/** The caption above the first row of a part of a form (UX notes 6.1: Name, Organisation). */
export const CAPTIONS: Record<string, string> = {
  contact_given: "Name",
  contact_organisation: "Organisation",
};

/** The words of the block that says what Import into the form could not place (criterion 24):
 * property names only, never a value. */
export function notKeptLine(names: string[]): string {
  const count = names.length;
  return `${count} ${count === 1 ? "line" : "lines"} not kept: ${names.join(", ")}.`;
}

/** Whether the Content group of this block is the QR studio's: the code has a Content type row. */
export function isQrContent(rows: GeneratedRow[]): boolean {
  return rows.some((row) => row.key === "content_type");
}

/** The rows drawn as a pick list: a choice of more than eight options or one with a detail (UX notes 7, 5.9). */
export const PICK_KEYS: ReadonlySet<string> = new Set(["location_map", "social_platform"]);

/** The glyph name of an on/off row of a form (the default is the check). */
export const TOGGLE_SYMBOLS: Record<string, string> = {
  wifi_hidden: "WifiOff",
  calendar_all_day: "CalendarDays",
  json_validate: "CheckCheck",
};

/** Compact's tooltip: the saving before the press ("Saves 120 bytes"). */
export function compactTooltip(saved: number): string {
  return `Saves ${saved} ${saved === 1 ? "byte" : "bytes"}`;
}

/** The key a fix writes to: its own, else the row of the problem. */
export function fixTarget(fix: { key?: string }, rowKey: string): string {
  return fix.key ?? rowKey;
}
