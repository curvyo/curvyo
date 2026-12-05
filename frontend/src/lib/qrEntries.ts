// The pure rules of a repeated part of a QR code form (`specs/0170-qr-studio` UX notes section 6.2,
// ADR 0108 decision 4): which entries are drawn, what Add, Remove and an edit write, where focus goes.
// An empty entry is view state: it is drawn but never stored and never encoded; the first text in it
// writes the list. Which entries encode, what is a valid number, the cap's meaning are Rust's; the cap
// itself comes from the schema.

import type { GeneratedEntry, GeneratedOption } from "@/lib/generatedView";

/** An entry drawn but not stored yet: only its kind is known (`undefined` for a list without kinds). */
export interface Blank {
  type?: string;
}

/** What a part draws now. */
export interface Shown {
  /** The entries, stored ones first, then the blanks. */
  entries: GeneratedEntry[];
  /** How many of them are stored. */
  stored: number;
}

/** Whether an entry holds no text at all (its kind does not count). */
export function isEmpty(entry: GeneratedEntry): boolean {
  return Object.entries(entry).every(([key, text]) => key === "type" || (text ?? "") === "");
}

/** The kind an added entry starts with: the first one no entry uses yet, else the last kind's
 * successor-less default, the first (UX notes 6.2: Phones start Mobile, Work, Home, Other). */
export function nextKind(kinds: GeneratedOption[], used: (string | undefined)[]): string | undefined {
  if (kinds.length === 0) {
    return undefined;
  }
  const free = kinds.find((kind) => !used.includes(kind.id));
  return (free ?? kinds[kinds.length - 1]).id;
}

/** The entries to draw: the stored ones and the blanks; an empty part draws one blank. */
export function shownEntries(stored: GeneratedEntry[], blanks: Blank[], kinds: GeneratedOption[]): Shown {
  const extra = stored.length === 0 && blanks.length === 0 ? [{ type: nextKind(kinds, []) }] : blanks;
  return {
    entries: [...stored, ...extra.map((blank) => ({ ...(blank.type === undefined ? {} : { type: blank.type }) }))],
    stored: stored.length,
  };
}

/** Whether Add is offered: below the cap (the button is hidden at the cap). */
export function canAdd(count: number, max: number): boolean {
  return count < max;
}

/** The blanks after Add: one more, with the next unused kind. */
export function afterAdd(
  stored: GeneratedEntry[],
  blanks: Blank[],
  kinds: GeneratedOption[],
  max: number,
): Blank[] {
  if (!canAdd(stored.length + Math.max(blanks.length, stored.length === 0 ? 1 : 0), max)) {
    return blanks;
  }
  const lead = stored.length === 0 && blanks.length === 0 ? [{ type: nextKind(kinds, []) }] : blanks;
  const used = [...stored.map((entry) => entry.type), ...lead.map((blank) => blank.type)];
  return [...lead, { type: nextKind(kinds, used) }];
}

/** The list a commit writes: every shown entry, the empty ones left out. */
export function toWrite(entries: GeneratedEntry[]): GeneratedEntry[] {
  return entries.filter((entry) => !isEmpty(entry));
}

/** `entries` with `patch` applied to the entry at `at` (a text of one field, or its kind). */
export function patched(entries: GeneratedEntry[], at: number, patch: GeneratedEntry): GeneratedEntry[] {
  return entries.map((entry, index) => (index === at ? { ...entry, ...patch } : entry));
}

/** `entries` without the one at `at`. */
export function without(entries: GeneratedEntry[], at: number): GeneratedEntry[] {
  return entries.filter((_, index) => index !== at);
}

/** Where focus goes after Remove at `at`, with `remaining` entries left (UX notes 6.2): the next
 * entry's field (it now has index `at`), else the previous one's, else the part's Add button
 * (`"add"`). */
export function focusAfterRemove(at: number, remaining: number): number | "add" {
  if (remaining <= 0) {
    return "add";
  }
  return at < remaining ? at : at - 1;
}

/** The blanks after the stored list grew or shrank: a stored entry used up a blank. */
export function reconcile(blanks: Blank[], before: number, after: number): Blank[] {
  const grown = Math.max(0, after - before);
  return grown === 0 ? blanks : blanks.slice(grown);
}

/** The accessible name of an entry's field: "Phone 2", "Address 2, City" (UX notes 14). */
export function entryName(part: string, at: number, field?: string): string {
  const singular = part.endsWith("s") ? part.slice(0, -1) : part;
  return field ? `${singular} ${at + 1}, ${field}` : `${singular} ${at + 1}`;
}

/** The text of the part's Add button and tooltip: "Add phone". */
export function addName(part: string): string {
  const singular = part.endsWith("s") ? part.slice(0, -1) : part;
  return `Add ${singular.toLowerCase()}`;
}

/** Whether the part holds any text (the filled count of More fields). */
export function isFilled(entries: GeneratedEntry[]): boolean {
  return entries.some((entry) => !isEmpty(entry));
}
