// The block "Differs from machine" (`specs/cac8` UX notes sections 2, 3 and 8): what the session
// answers for a page or a machine, and the one live-region line for a change of the set of
// differing fields. The comparison is Rust's; this file only reads its answer. No React and no `@/`
// import, so the tests load it without a bundler.

/** One difference: the field's key and name, the text "Curvyo → machine unit" and the spoken text
 * of the value ("Curvyo 100 mm, machine 80 mm"; the name is read from the row's own label). */
export interface DifferenceRow {
  key: string;
  name: string;
  text: string;
  spoken: string;
}

/** The block while the controller reports its settings: its rows, none when nothing differs. */
export interface DifferencesBlock {
  rows: DifferenceRow[];
}

/** The session's answer, `null` when the controller reported no settings or there is no machine. */
export function decodeBlock(json: string): DifferencesBlock | null {
  try {
    const value = JSON.parse(json) as { reported?: boolean; rows?: DifferenceRow[] } | null;
    if (value === null || value.reported !== true || !Array.isArray(value.rows)) return null;
    return { rows: value.rows };
  } catch {
    return null;
  }
}

/** The settings of a link entry's controller as the session reads them; `"null"` without any. */
export function settingsJson(settings: unknown): string {
  return settings === null || settings === undefined ? "null" : JSON.stringify(settings);
}

/**
 * The polite line for a change of the set of differing fields: only when the set goes from empty
 * to not empty or gains a field (UX 8). Never after a Take or when the block leaves.
 */
export function announceText(before: readonly string[], after: readonly string[]): string {
  if (after.length === 0) return "";
  const gained = before.length === 0 || after.some((name) => !before.includes(name));
  return gained ? `Differs from machine: ${after.join(", ")}` : "";
}

/**
 * The one announcer of the app, keyed by machine and place, so two places on screen read nothing
 * twice. A field that leaves the set clears the line, so a return of it is read again.
 */
export function createAnnouncer() {
  const last = new Map<string, string[]>();
  const listeners = new Set<() => void>();
  let message = "";
  return {
    /** The reader of one machine and place tells the names it shows now. */
    report(key: string, names: readonly string[]) {
      const earlier = last.get(key) ?? [];
      const next = announceText(earlier, names);
      last.set(key, [...names]);
      const before = message;
      const shrank = names.length === 0 || earlier.some((name) => !names.includes(name));
      message = next !== "" ? next : shrank ? "" : message;
      if (message !== before) for (const listener of listeners) listener();
    },
    get: () => message,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}

export const differenceAnnouncer = createAnnouncer();
