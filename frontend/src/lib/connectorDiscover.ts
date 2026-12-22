// The Find connectors list (`specs/0173-connector-network` slice 3, UX notes section 5): what the
// host's search answers, the rows and the one muted line they make. No React and no `@/` import,
// so the tests load it without a bundler.

/** One connector the host found on the local network. */
export interface Discovered {
  name: string;
  /** `ip:port` for the Connector address field; this computer's own connector is `127.0.0.1:<port>`. */
  address: string;
  proto: number;
  local: boolean;
  /** The connector waits for its first setup (TXT `setup=open`); never set for an entry on this computer. */
  setupOpen: boolean;
}

/** `Snapshot` of the host: what the search has found so far. */
export interface Found {
  available: boolean;
  reason: string | null;
  searching: boolean;
  entries: Discovered[];
}

/** The connector protocol this app speaks (`curvyo-connector-core`'s `PROTOCOL_VERSION`). */
export const APP_PROTOCOL = 1;
/** How often the list is read while it is open (NW10). */
export const READ_MS = 500;
export const SEARCHING = "Searching";
export const NONE_FOUND = "No connectors found";

export interface FoundRow {
  id: string;
  name: string;
  detail: string;
}

/** The detail of a row: the address, and "newer version" or "older version" for a connector that
 * speaks another protocol (NW8: it stays listed and can be picked), else "not set up yet" for one
 * that waits for its first setup. One detail, never two: the version wins (`specs/crx6` X17). */
export function detailOf(entry: Discovered): string {
  if (entry.proto > APP_PROTOCOL) return `${entry.address} · newer version`;
  if (entry.proto < APP_PROTOCOL) return `${entry.address} · older version`;
  if (entry.setupOpen && !entry.local) return `${entry.address} · not set up yet`;
  return entry.address;
}

/** Whether the pick of this row runs Test: only a row that reads "not set up yet". A row that
 * shows the version detail picks as an unmarked row (`specs/crx6` criterion 24). */
export function runsTestOnPick(found: Found | null, id: string): boolean {
  if (found === null || !found.available) return false;
  const entry = found.entries.find((e) => `${e.address}|${e.name}` === id);
  return entry !== undefined && entry.proto === APP_PROTOCOL && entry.setupOpen && !entry.local;
}

/** The rows in the order the host gave (it sorts by name, then address); `[]` while unavailable. */
export function rowsOf(found: Found | null): FoundRow[] {
  if (found === null || !found.available) return [];
  return found.entries.map((e) => ({ id: `${e.address}|${e.name}`, name: e.name, detail: detailOf(e) }));
}

/** The muted line above the rows (UX notes 5.3); `undefined` when there are rows. */
export function noteOf(found: Found | null): string | undefined {
  if (found === null) return SEARCHING;
  if (!found.available) return `Not available on this computer: ${found.reason ?? "unknown reason"}`;
  if (found.entries.length > 0) return undefined;
  return found.searching ? SEARCHING : NONE_FOUND;
}

/** The address a row stands for. */
export function addressOfRow(found: Found | null, id: string): string | null {
  return found?.entries.find((e) => `${e.address}|${e.name}` === id)?.address ?? null;
}

/** Whether the Find connectors button exists: the desktop app on Linux only (NW7). */
export function canFind(isDesktop: boolean, platform: string): boolean {
  return isDesktop && platform === "linux";
}

/** The search's lifetime: it starts when the list opens, is read every [`READ_MS`] while it is
 * open, and ends the moment the list closes, however it closes (UX notes 5.2). Nothing runs
 * while it is closed. */
export interface FindSession {
  open(): void;
  close(): void;
}

/** The host calls of one search; the connector's by default, the cloud finder passes its own. */
export interface FindCommands {
  start: () => Promise<unknown>;
  read: () => Promise<unknown>;
  stop: () => Promise<unknown>;
}

export function createFindSession<T = Found>(deps: {
  invoke: (command: string) => Promise<unknown>;
  every: (run: () => void, ms: number) => () => void;
  onFound: (found: T) => void;
  commands?: FindCommands;
}): FindSession {
  const commands: FindCommands = deps.commands ?? {
    start: () => deps.invoke("connector_discover_start"),
    read: () => deps.invoke("connector_discover_read"),
    stop: () => deps.invoke("connector_discover_stop"),
  };
  let stopTimer: (() => void) | null = null;
  const read = () => {
    void commands.read().then(
      (found) => {
        // An answer that arrives after the list closed is dropped.
        if (stopTimer !== null) deps.onFound(found as T);
      },
      () => undefined,
    );
  };
  return {
    open() {
      if (stopTimer !== null) return;
      stopTimer = deps.every(read, READ_MS);
      void commands.start().then(read, () => undefined);
    },
    close() {
      if (stopTimer === null) return;
      stopTimer();
      stopTimer = null;
      void commands.stop().catch(() => undefined);
    },
  };
}
