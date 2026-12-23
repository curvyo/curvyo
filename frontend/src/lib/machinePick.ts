import type { ElementType } from "react";

// The machine database pick (`specs/cac8` slice 3, UX notes section 10): decoding the session's
// listing, the search filter, the preselected choice and the one-line state of a row.

/** What a row of the pick can do. */
export type RowState = "pickable" | "unsupported" | "placeholder" | "unreadable";

/** One axis of choices of an entry ("Module": lu2-10a, lu3-20a ...). */
export interface PickAxis {
  name: string;
  label: string;
  choices: { id: string; name: string }[];
}

/** One entry of the release as the session lists it. */
export interface PickRow {
  id: string;
  name: string;
  vendor: string;
  line2: string;
  state: RowState;
  axes: PickAxis[];
}

/** The rows of one family and the release the copy in the app names. */
export interface PickListing {
  release: { tag: string; commit: string };
  rows: PickRow[];
}

const STATES: RowState[] = ["pickable", "unsupported", "placeholder", "unreadable"];

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

/** The listing from the session's JSON; an empty one when the text is not that. */
export function decodeListing(text: string): PickListing {
  const empty: PickListing = { release: { tag: "", commit: "" }, rows: [] };
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return empty;
  }
  if (!isObject(value) || !isObject(value.release) || !Array.isArray(value.rows)) return empty;
  const { tag, commit } = value.release;
  const rows = value.rows.filter(
    (r): r is PickRow =>
      isObject(r) &&
      typeof r.id === "string" &&
      typeof r.name === "string" &&
      typeof r.line2 === "string" &&
      STATES.includes(r.state as RowState) &&
      Array.isArray(r.axes),
  );
  return { release: { tag: typeof tag === "string" ? tag : "", commit: typeof commit === "string" ? commit : "" }, rows };
}

/** "Machine database v1 · 71ac7d9"; without a tag or commit only what is known. */
export function releaseLine(listing: Pick<PickListing, "release">): string {
  const { tag, commit } = listing.release;
  return ["Machine database", [tag, commit].filter((part) => part !== "").join(" · ")].filter((part) => part !== "").join(" ");
}

/** 'No machine matches "acme 50".' (UX 10.8). */
export function noMatchText(query: string): string {
  return `No machine matches "${query.trim()}".`;
}

/** A built-in or Blank row of Add machine's pick (`specs/0171`), listed after the database run. */
export interface BuiltInRow {
  id: string;
  name: string;
  line2: string;
}

/** One family of the pick: its database rows, then its built-ins (Blank last). */
export interface PickGroup {
  family: string;
  word: string;
  icon?: ElementType;
  database: PickRow[];
  builtIn: BuiltInRow[];
}

/** What one line of the open pick is (UX 10.2): a sticky family heading, a caption over a run, a row. */
export type PickItem =
  | { kind: "heading"; key: string; word: string; icon?: ElementType; count: string }
  | { kind: "caption"; key: string; text: string }
  | { kind: "row"; key: string; family: string; source: "database" | "builtin"; row: PickRow };

/** "41", and "13 of 41" while the search holds text (UX 10.2). */
export function countText(shown: number, total: number, query: string): string {
  return query.trim() === "" ? `${total}` : `${shown} of ${total}`;
}

/**
 * The lines of the open pick: per family (in the order given) a heading when `headings`, the
 * "Machine database" run, then the "Built in" run, both filtered by `query`. The captions stand
 * only in a family that has database rows at all; a family with no matching row has no heading.
 */
export function buildItems(groups: PickGroup[], query: string, headings: boolean): PickItem[] {
  const items: PickItem[] = [];
  for (const group of groups) {
    const database = filterRows(group.database, query);
    const builtIn = group.builtIn
      .map((b): PickRow => ({ id: b.id, name: b.name, vendor: "", line2: b.line2, state: "pickable", axes: [] }))
      .filter((r) => filterRows([r], query).length > 0);
    if (database.length + builtIn.length === 0) continue;
    const captions = group.database.length > 0;
    if (headings) {
      items.push({
        kind: "heading",
        key: `heading:${group.family}`,
        word: group.word,
        icon: group.icon,
        count: countText(database.length + builtIn.length, group.database.length + group.builtIn.length, query),
      });
    }
    if (captions && database.length > 0) items.push({ kind: "caption", key: `caption:${group.family}:database`, text: "Machine database" });
    for (const row of database) items.push({ kind: "row", key: `${group.family}:database:${row.id}`, family: group.family, source: "database", row });
    if (captions && builtIn.length > 0) items.push({ kind: "caption", key: `caption:${group.family}:builtin`, text: "Built in" });
    for (const row of builtIn) items.push({ kind: "row", key: `${group.family}:builtin:${row.id}`, family: group.family, source: "builtin", row });
  }
  return items;
}

/** The rows whose name or vendor contains `query` (case-insensitive); all of them when it is blank. */
export function filterRows(rows: PickRow[], query: string): PickRow[] {
  const q = query.trim().toLowerCase();
  if (q === "") return rows;
  return rows.filter((r) => `${r.name} ${r.vendor}`.toLowerCase().includes(q));
}

/** The first choice of every axis: what the variant box preselects (criterion 32). */
export function defaultChoice(row: PickRow): string[] {
  return row.axes.map((axis) => axis.choices[0]?.id ?? "");
}

/** The choice as the text the session takes: one variant id per axis, comma separated. */
export function variantsText(choice: string[]): string {
  return choice.join(",");
}

/** The session's answer for a choice: its second line or why it cannot be picked. */
export type ChoiceLine = { line2: string } | { error: string };

/** The choice line from the session's JSON; an error when the text is not that. */
export function decodeChoice(text: string): ChoiceLine {
  try {
    const value: unknown = JSON.parse(text);
    if (isObject(value) && typeof value.line2 === "string") return { line2: value.line2 };
    if (isObject(value) && typeof value.error === "string") return { error: value.error };
  } catch {
    // Falls through to the error below.
  }
  return { error: "This choice cannot be read." };
}

/** Whether a row can be picked (the others are listed with their reason, `aria-disabled`). */
export function pickable(row: PickRow): boolean {
  return row.state === "pickable";
}
