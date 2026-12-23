// Which mode a browser's workspace link runs in (`specs/yccg-cloud` c2, plan C2.2 stage 3,
// ux-notes 20.13 A2): a kept workspace syncs whole in all mode, every other one in subset mode from
// its stored cursors, and only the open and the kept workspaces hold a live connection. Pure and
// free of imports so the node tests run it.

/** What `workspace_use_subset` and `workspace_keep` take (`lib/workspaceStore.ts`'s `HeldStreams`). */
export interface Held {
  untagged: number;
  streams: [string, number][];
  /** The documents whose file is here (Keep fetches only the others). */
  here?: string[];
}

/** The calls of a workspace session this needs (`WasmSession`). */
export interface ModeSession {
  workspace_use_subset(heldJson: string): boolean;
  workspace_keep(keep: boolean, heldJson: string): boolean;
}

/** Nothing stored yet. */
export const NOTHING_HELD: Held = { untagged: 0, streams: [] };

/** The JSON shape both calls take. */
export function heldJson(held: Held): string {
  return JSON.stringify({ untagged: held.untagged, streams: held.streams, ...(held.here ? { here: held.here } : {}) });
}

/** What Keep on this device passes: `here` (the documents whose file is here) only for a
 * workspace that was already kept, whose link starts in all mode with every file whole; pressed
 * in subset mode a file without a stored cursor may be partial (an opening still receiving), so
 * it is fetched again (architect review 2 of c2, must 4). */
export function heldForKeep(held: Held, facts: { alreadyKept: boolean }): Held {
  return facts.alreadyKept ? held : { untagged: held.untagged, streams: held.streams };
}

/** A browser link that just started (resume, join): subset mode unless its workspace is kept; a
 * kept one is kept again, so the documents not here are fetched first (c2 fault 1 c). The desktop
 * holds every workspace whole and is left in all mode. Whether the session took it. */
export function startInMode(session: ModeSession, facts: { browser: boolean; kept: boolean }, held: Held): boolean {
  if (!facts.browser) {
    return true;
  }
  if (facts.kept) {
    return session.workspace_keep(true, heldJson(heldForKeep(held, { alreadyKept: true })));
  }
  return session.workspace_use_subset(heldJson(held));
}

/** Whether a workspace that is not open has a background link on this device: on the desktop every
 * synced one, in a browser only a kept one (20.13 A2). */
export function backgroundWanted(facts: { browser: boolean; kept: boolean }): boolean {
  return !facts.browser || facts.kept;
}

/** Whether a background link a browser does not want any longer stops now: not kept, not fetching
 * a list for an opening, and nothing of it waits for the room (its unsent edits go out first). */
export function backgroundDone(facts: { browser: boolean; kept: boolean; fetchingList: boolean; waiting: number; online: boolean }): boolean {
  return !backgroundWanted(facts) && !facts.fetchingList && facts.online && facts.waiting === 0;
}

/** The kept workspaces of this browser (`<id>|k`), known at once wherever a link starts. */
export class KeptWorkspaces {
  private readonly ids = new Set<string>();

  /** Replaces the set with what the store holds. */
  load(ids: Iterable<string>): void {
    this.ids.clear();
    for (const id of ids) {
      this.ids.add(id);
    }
  }

  has(id: string): boolean {
    return this.ids.has(id);
  }

  set(id: string, on: boolean): void {
    if (on) {
      this.ids.add(id);
    } else {
      this.ids.delete(id);
    }
  }
}

/** The page's one set. */
export const keptHere = new KeptWorkspaces();
