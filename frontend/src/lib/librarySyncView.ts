/**
 * The decoder of the library sync's view (`specs/0116-library-sync`, the group glue's
 * `library_view_json`): the per-item toggles of the machines and materials and the library
 * stream's state, every field checked at runtime. A value of the wrong shape decodes to `null`
 * and the rows show the greyed toggle rather than a guess. The row rules drawn from the view
 * (the glyph, the tooltip's second line) and the first-sync confirm's rule (criterion 3) are
 * here as pure functions, so the tests load them without a bundler.
 */

export interface LibraryToggleRow {
  id: string;
  sync: boolean;
}

/** The group's library view as the rows read it. */
export interface LibrarySyncView {
  /** The font entries, by the SHA-256 of the file (`0116` slice 2). */
  fonts: LibraryToggleRow[];
  machines: LibraryToggleRow[];
  materials: LibraryToggleRow[];
  /** The generator presets that have an entry (`specs/0151` slice 3): only ones switched on once;
   * absent from a glue that lists none. */
  generator_presets?: LibraryToggleRow[];
  /** The CNC tools (`specs/0161` criterion 67), absent from a build without tools. */
  tools?: LibraryToggleRow[];
  /** Whether the group session is connected. */
  online: boolean;
  /** Whether every library change went out and the relay acknowledged it. */
  acked: boolean;
  /** The toggle tooltip's second line, formatted in Rust ("In sync with 2 devices."). */
  state: string;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function rows(value: unknown): LibraryToggleRow[] | null {
  if (!Array.isArray(value)) {
    return null;
  }
  const rows: LibraryToggleRow[] = [];
  for (const row of value) {
    if (!isObject(row) || typeof row.id !== "string" || typeof row.sync !== "boolean") {
      return null;
    }
    rows.push({ id: row.id, sync: row.sync });
  }
  return rows;
}

/** The view of `text`, or `null` on any wrong shape. */
export function decodeLibrarySync(text: string): LibrarySyncView | null {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return null;
  }
  if (!isObject(parsed)) {
    return null;
  }
  const fonts = parsed.fonts === undefined ? [] : rows(parsed.fonts);
  const machines = rows(parsed.machines);
  const materials = rows(parsed.materials);
  const presets = parsed.generator_presets === undefined ? [] : rows(parsed.generator_presets);
  const tools = parsed.tools === undefined ? [] : rows(parsed.tools);
  if (
    presets === null ||
    tools === null ||
    fonts === null ||
    machines === null ||
    materials === null ||
    typeof parsed.online !== "boolean" ||
    typeof parsed.acked !== "boolean" ||
    typeof parsed.state !== "string"
  ) {
    return null;
  }
  const view: LibrarySyncView = {
    fonts,
    machines,
    materials,
    online: parsed.online,
    acked: parsed.acked,
    state: parsed.state,
  };
  if (presets.length > 0) {
    view.generator_presets = presets;
  }
  if (tools.length > 0) {
    view.tools = tools;
  }
  return view;
}

/** Whether the item `id` of `kind` syncs. An item without an entry in the group's list never
 * synced (declined first sync, made before pairing): it has its own state, the plain cloud, and
 * pressing its toggle turns it on, the first sync of that one item. Without a group (`null`)
 * the toggles are greyed and show the stored state, on by default (Frage 214 A). */
export function librarySyncOn(
  view: LibrarySyncView | null,
  kind: "machines" | "materials" | "generator_presets" | "tools",
  id: string,
): boolean {
  if (view === null) {
    // A preset is off until switched on (`specs/0151` criterion 25), also while greyed.
    return kind !== "generator_presets";
  }
  return (view[kind] ?? []).find((row) => row.id === id)?.sync ?? false;
}

/** The glyph the toggle shows (UX notes §1): `RefreshCw` while this item transfers, `CloudOff`
 * while offline or refused, else `CloudSync`; an off or greyed toggle always keeps the cloud. */
export type LibrarySyncGlyph = "cloud" | "transferring" | "offline";

export function librarySyncGlyph(on: boolean, greyed: boolean, online: boolean, acked: boolean): LibrarySyncGlyph {
  if (!on || greyed) {
    return "cloud";
  }
  return online ? (acked ? "cloud" : "transferring") : "offline";
}

/** The first-sync confirm's answer (criterion 3): confirming runs the first sync (every item
 * on), declining syncs nothing and keeps the items local; each item can be switched on later. */
export function firstSyncAnswer(confirm: boolean, firstSync: () => void, decline: () => void = () => undefined): void {
  if (confirm) {
    firstSync();
  } else {
    decline();
  }
}

/** The stored answer of the first-sync confirm: `""` while unanswered. */
export type FirstSyncAnswer = "" | "yes" | "no";

/** Whether the first-sync confirm shows: in a group whose library list holds no entry yet (no font, machine or material) and
 * while the maker has not answered. Either answer, or another device's first sync, ends it. */
export function firstSyncAsked(view: LibrarySyncView | null, answer: FirstSyncAnswer): boolean {
  return view !== null && answer === "" && view.fonts.length === 0 && view.machines.length === 0 && view.materials.length === 0;
}
