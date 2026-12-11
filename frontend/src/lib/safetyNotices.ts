// The safety checklists on this device (`specs/bjx3-safety-notices`): the texts the wasm gives,
// and the tick "Don't show this again" kept per family and text version in the webview's own
// storage. Never in the project file, a record or the library (criterion 8). Every access is
// guarded: storage that cannot be read, or a damaged value, means the checklist shows (criterion
// 15). Pure, so the tests load it without a bundler.

/** The storage key; the value is `{"<family>": <text version>}`. */
export const SAFETY_TICKS_KEY = "curvyo.safety-notices";

/** One hazard line: the bold word (without its period) and the imperatives after it. */
export interface SafetyHazard {
  word: string;
  text: string;
}

/** The checklist of one family, as `safety_notices_json` gives it. */
export interface SafetyNotice {
  family: string;
  heading: string;
  version: number;
  hazards: SafetyHazard[];
  /** The fixed lines below the divider: the emergency stop, then the responsibility line. */
  closing: string[];
}

/** The part of `Storage` this module uses, so a test can hand in a fake. */
export interface TickStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

function defaultStorage(): TickStorage | undefined {
  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
}

function strings(value: unknown): string[] | null {
  return Array.isArray(value) && value.every((v) => typeof v === "string") ? (value as string[]) : null;
}

/** The checklists of `json`; a broken entry is left out. */
export function readNotices(json: string): SafetyNotice[] {
  let value: unknown;
  try {
    value = JSON.parse(json);
  } catch {
    return [];
  }
  if (!Array.isArray(value)) return [];
  return value.flatMap((entry: unknown) => {
    if (typeof entry !== "object" || entry === null) return [];
    const r = entry as Record<string, unknown>;
    const closing = strings(r.closing);
    if (typeof r.family !== "string" || typeof r.heading !== "string" || typeof r.version !== "number" || closing === null) return [];
    if (!Array.isArray(r.hazards)) return [];
    const hazards = r.hazards.flatMap((h: unknown) => {
      const hazard = h as Record<string, unknown> | null;
      return typeof hazard?.word === "string" && typeof hazard.text === "string" ? [{ word: hazard.word, text: hazard.text }] : [];
    });
    if (hazards.length !== r.hazards.length) return [];
    return [{ family: r.family, heading: r.heading, version: r.version, hazards, closing }];
  });
}

function readAll(storage: TickStorage | undefined): Record<string, number> {
  try {
    const value: unknown = JSON.parse(storage?.getItem(SAFETY_TICKS_KEY) ?? "{}");
    if (typeof value !== "object" || value === null || Array.isArray(value)) return {};
    const ticks: Record<string, number> = {};
    for (const [family, version] of Object.entries(value)) {
      if (Number.isInteger(version) && (version as number) >= 0) ticks[family] = version as number;
    }
    return ticks;
  } catch {
    return {};
  }
}

/** The text version of `family` the maker ticked away, `null` for none, a damaged value or
 * storage that cannot be read. */
export function readTick(family: string, storage: TickStorage | undefined = defaultStorage()): number | null {
  return readAll(storage)[family] ?? null;
}

/** Stores the tick of `family` for text `version`. Returns whether it was kept; a failing write
 * changes nothing else. */
export function writeTick(family: string, version: number, storage: TickStorage | undefined = defaultStorage()): boolean {
  try {
    if (storage === undefined) return false;
    storage.setItem(SAFETY_TICKS_KEY, JSON.stringify({ ...readAll(storage), [family]: version }));
    return true;
  } catch {
    return false;
  }
}

/** Removes the tick of `family`: the next start shows its checklist (criterion 14). */
export function clearTick(family: string, storage: TickStorage | undefined = defaultStorage()): boolean {
  try {
    if (storage === undefined) return false;
    const { [family]: _removed, ...rest } = readAll(storage);
    storage.setItem(SAFETY_TICKS_KEY, JSON.stringify(rest));
    return true;
  } catch {
    return false;
  }
}

/** The tick as the wasm rule takes it: below zero for none. */
export function tickArgument(tick: number | null): number {
  return tick ?? -1;
}

/** The key a family's disclosure has in the Machines tab's open set (`machinesTabMemory.ts`). */
export const safetyRowKey = (family: string): string => `safety:${family}`;
