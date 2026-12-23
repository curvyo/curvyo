// A shared workspace's live tree in the page (`specs/0095-workspace` criteria 35 to 41): what the
// host's scan and the session's disk plan carry, and the small rules the page applies when it
// runs the plan's steps. Pure, so `tests/sharedTree.test.ts` covers it; the plan is Rust's.

import { type AwayDocument, parseAway } from "./awayRows.ts";
import { samePath } from "./workspaceRows.ts";

/** The host's scan of a shared workspace (`scan_shared_workspace`). */
export interface SharedScan {
  entries: unknown[];
  folders: string[][];
  documents: { path: string[]; share: string | null }[];
  known: { document: string; path: string[] }[];
}

/** One file operation of the session's disk plan. */
export type DiskStep =
  | { kind: "create-folder"; path: string[] }
  | { kind: "move"; from: string[]; to: string[] }
  | { kind: "write"; path: string[]; document: string }
  | { kind: "keep"; path: string[]; document: string }
  | { kind: "trash-document"; path: string[]; document: string; by: string }
  | { kind: "trash"; path: string[] };

/** The session's disk plan. */
export interface DiskPlan {
  steps: DiskStep[];
  missing: string[][];
  outside: string[][];
  blocked: string[][];
  settled: { document: string; path: string[] }[];
  /** Subset mode: listed documents that are not on this device (`specs/yccg-cloud` 20.2). */
  away: AwayDocument[];
  /** The list's time (unix ms) of each document here: a browser's row shows it (c2 fault 1 a). */
  times: ListTime[];
}

/** One document's time as the list holds it. */
export interface ListTime {
  path: string[];
  modified: number;
}

function parseTimes(value: unknown): ListTime[] {
  if (!Array.isArray(value)) {
    return [];
  }
  return value.filter(
    (t): t is ListTime =>
      Array.isArray(t?.path) && t.path.every((p: unknown) => typeof p === "string") && typeof t?.modified === "number",
  );
}

/** Reads the session's plan; empty or unreadable text is no plan (no shared workspace). */
export function parseDiskPlan(json: string): DiskPlan | null {
  if (json === "") {
    return null;
  }
  try {
    const value = JSON.parse(json) as Partial<DiskPlan>;
    return {
      steps: value.steps ?? [],
      missing: value.missing ?? [],
      outside: value.outside ?? [],
      blocked: value.blocked ?? [],
      settled: value.settled ?? [],
      away: parseAway((value as { away?: unknown }).away),
      times: parseTimes((value as { times?: unknown }).times),
    };
  } catch {
    return null;
  }
}

/** What happens to a deleted document's file (criterion 40): trashed; the open document is
 * closed first; with unsaved changes it is held until saved elsewhere or discarded. */
export type TrashChoice = "trash" | "close-then-trash" | "hold";

export function trashChoice(path: readonly string[], openPath: readonly string[] | null, dirty: boolean): TrashChoice {
  if (!samePath(path, openPath)) {
    return "trash";
  }
  return dirty ? "hold" : "close-then-trash";
}

/** Where a workspace document keeps its file, as the session answers (`workspace_document_place`). */
export type DocumentPlace = { kind: "file"; path: string[] } | { kind: "deleted" } | { kind: "unknown" };

export function parsePlace(json: string): DocumentPlace {
  if (json === "") {
    return { kind: "unknown" };
  }
  try {
    const value = JSON.parse(json) as { path?: string[]; deleted?: boolean };
    if (value.deleted) {
      return { kind: "deleted" };
    }
    return value.path ? { kind: "file", path: value.path } : { kind: "unknown" };
  } catch {
    return { kind: "unknown" };
  }
}

/** One row of the Deleted list (`ux-notes.md` section 5). */
export interface DeletedRow {
  node: string;
  name: string;
  kind: "folder" | "document";
  document: string;
  line: string;
}

export function parseDeleted(json: string): DeletedRow[] {
  try {
    return JSON.parse(json) as DeletedRow[];
  } catch {
    return [];
  }
}

/** What the rows show beside the plan (`specs/yccg-cloud` 20.3, 20.8): the room cannot be
 * reached, a browser names the rows here, the documents stuck for good. */
export interface RowFacts {
  offline: boolean;
  onDevice: boolean;
  stuck: string[][];
}

/** The session's stuck documents (`workspace_stuck_paths_json`); anything malformed is none. */
export function parseStuck(json: string): string[][] {
  try {
    const value: unknown = JSON.parse(json);
    return Array.isArray(value)
      ? value.filter((p): p is string[] => Array.isArray(p) && p.every((part: unknown) => typeof part === "string"))
      : [];
  } catch {
    return [];
  }
}

const NO_FACTS: RowFacts = { offline: false, onDevice: false, stuck: [] };

/** The row states the tree shows for a plan (`WasmWorkspace.set_shared_states`). */
export function sharedStates(plan: DiskPlan | null, receiving: string[][], facts: RowFacts = NO_FACTS): string {
  if (!plan) {
    return JSON.stringify({ shared: false });
  }
  // Only what applies is written, so a desktop's plan reads as it did before c2.
  return JSON.stringify({
    shared: true,
    outside: plan.outside,
    missing: plan.missing,
    receiving,
    ...(plan.away.length > 0 ? { away: plan.away.map((a) => ({ path: a.path, modified: a.modified })) } : {}),
    ...(facts.offline ? { offline: true } : {}),
    ...(facts.onDevice ? { on_device: true } : {}),
    // A browser's file was written when it arrived here; its row shows the list's time.
    ...(facts.onDevice && plan.times.length > 0 ? { times: plan.times } : {}),
    ...(facts.stuck.length > 0 ? { stuck: facts.stuck } : {}),
  });
}
