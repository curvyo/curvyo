// The last known maintenance tasks of each connector, kept on this device only (criterion 14;
// `specs/zxzg-machine-maintenance` MM1): never in the project file or the library. Keyed by the
// connector's fingerprint, with the profile that last read it. Every access is guarded: private
// windows and blocked site data throw, and the page works without it. A cache of slice 1 holds
// the old task form; it is read in the units form.
import { type Seen, type ServiceTask, type UnitTask, unitTaskOf } from "./serviceState.ts";

export const SERVICE_SEEN_KEY = "curvyo.service-seen";

export interface SeenStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

interface Stored {
  profiles: Record<string, string>;
  seen: Record<string, Seen>;
}

function defaultStorage(): SeenStorage | undefined {
  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
}

function read(storage: SeenStorage | undefined): Stored {
  const empty: Stored = { profiles: {}, seen: {} };
  try {
    const text = storage?.getItem(SERVICE_SEEN_KEY);
    if (!text) return empty;
    const value = JSON.parse(text) as Partial<Stored>;
    if (typeof value !== "object" || value === null) return empty;
    return { profiles: value.profiles ?? {}, seen: value.seen ?? {} };
  } catch {
    return empty;
  }
}

/** Remembers `tasks` of the connector `fingerprint` as read by `profileId` at `at`. */
export function rememberSeen(
  profileId: string,
  fingerprint: string,
  tasks: readonly (UnitTask | ServiceTask)[],
  at: string,
  storage: SeenStorage | undefined = defaultStorage(),
): void {
  try {
    const stored = read(storage);
    stored.profiles[profileId] = fingerprint;
    stored.seen[fingerprint] = { at, tasks: tasks.map(unitTaskOf) };
    storage?.setItem(SERVICE_SEEN_KEY, JSON.stringify(stored));
  } catch {
    // Nothing is kept; the section shows "Not reachable" instead of the last known state.
  }
}

/** The last known tasks of the connector `profileId` reads, and its fingerprint. */
export function seenOf(
  profileId: string,
  storage: SeenStorage | undefined = defaultStorage(),
): { fingerprint: string; seen: Seen } | null {
  const stored = read(storage);
  const fingerprint = stored.profiles[profileId];
  const seen = fingerprint === undefined ? undefined : stored.seen[fingerprint];
  if (fingerprint === undefined || seen === undefined || !Array.isArray(seen.tasks)) return null;
  try {
    return { fingerprint, seen: { at: seen.at, tasks: (seen.tasks as (UnitTask | ServiceTask)[]).map(unitTaskOf) } };
  } catch {
    return null;
  }
}
