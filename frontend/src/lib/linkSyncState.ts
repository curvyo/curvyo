// A workspace link's local sync state between the session and the host (`specs/yccg-cloud` c2,
// plan C2.4 and architect review 1 should 7): at a start the host's stored "the room is tagged"
// goes into the session; afterwards what the session hands out is stored: the fact once it holds,
// and (browser, subset mode) each stream's stored cursor when it changed; in the browser also the
// thumbnails of the workspace's documents (c2 stage 4, Frage 1hhm B): the held ones go in at the
// start, the session asks for the others after its list, and each one that arrived is stored.
// Pure, so the node tests run it with a fake host.

/** What this reads of a workspace session (`WasmSession`). */
export interface LinkSession {
  workspace_assume_tagged(): boolean;
  workspace_room_tagged(): boolean;
  workspace_stored_streams(): string;
  workspace_hold_thumbnails?(json: string): void;
  workspace_ask_thumbnails?(): number;
  workspace_take_thumbnail?(): Uint8Array | undefined;
}

/** Where the browser keeps a workspace's thumbnails (`<id>|t|<doc>`, never evicted). */
export interface ThumbnailHost {
  /** The held pictures' `[document, hash]` (hex). */
  held: (workspace: string) => Promise<[string, string][]>;
  store: (workspace: string, document: string, hash: string, png: Uint8Array) => Promise<void>;
}

function hexOf(bytes: Uint8Array): string {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** A taken thumbnail `document [16] ‖ hash [16] ‖ png`, `null` for a shorter one. */
export function parseTakenThumbnail(taken: Uint8Array): { document: string; hash: string; png: Uint8Array } | null {
  if (taken.length <= 32) {
    return null;
  }
  return { document: hexOf(taken.subarray(0, 16)), hash: hexOf(taken.subarray(16, 32)), png: taken.slice(32) };
}

/** Where the state is kept (the host commands of both builds; `streams` only in the browser). */
export interface LinkStateHost {
  tagged: (workspace: string) => Promise<boolean>;
  markTagged: (workspace: string) => Promise<void>;
  streams: ((workspace: string, json: string) => Promise<void>) | null;
  /** The browser's thumbnails; `null` on the desktop, which shows its files' own. */
  thumbnails?: ThumbnailHost | null;
}

export class LinkSyncState {
  private readonly host: LinkStateHost;
  /** The workspaces whose fact is stored (or is being stored). */
  private readonly marked = new Set<string>();
  /** The last stored cursors handed out per workspace. */
  private readonly written = new Map<string, string>();

  constructor(host: LinkStateHost) {
    this.host = host;
  }

  /** A link of `workspace` started on `session` (resume, join, hand-over): the stored fact goes in. */
  async start(session: LinkSession, workspace: string, live: () => boolean): Promise<void> {
    const tagged = await this.host.tagged(workspace).catch(() => false);
    if (tagged) {
      this.marked.add(workspace);
      if (live()) {
        session.workspace_assume_tagged();
      }
    }
    const thumbnails = this.host.thumbnails;
    if (thumbnails) {
      const held = await thumbnails.held(workspace).catch(() => []);
      if (held.length > 0 && live()) {
        session.workspace_hold_thumbnails?.(JSON.stringify(held));
      }
    }
  }

  /** One look: what the session hands out now is stored. Every write is on the caller's chain
   * (`chain`), so it never overtakes the files it follows. */
  pump(session: LinkSession, workspace: string, chain: (write: () => Promise<void>) => void): void {
    if (workspace === "") {
      // A join that has not named its room yet.
      return;
    }
    if (!this.marked.has(workspace) && session.workspace_room_tagged()) {
      this.marked.add(workspace);
      chain(() =>
        this.host.markTagged(workspace).catch(() => {
          this.marked.delete(workspace);
        }),
      );
    }
    this.pumpThumbnails(session, workspace, chain);
    const streams = this.host.streams;
    if (!streams) {
      return;
    }
    const json = session.workspace_stored_streams();
    if (json === "" || this.written.get(workspace) === json) {
      return;
    }
    this.written.set(workspace, json);
    chain(() =>
      streams(workspace, json).catch(() => {
        this.written.delete(workspace);
      }),
    );
  }

  /** The browser asks for the thumbnails its list names and stores the ones that arrived. */
  private pumpThumbnails(session: LinkSession, workspace: string, chain: (write: () => Promise<void>) => void): void {
    const thumbnails = this.host.thumbnails;
    if (!thumbnails) {
      return;
    }
    session.workspace_ask_thumbnails?.();
    for (let taken = session.workspace_take_thumbnail?.(); taken; taken = session.workspace_take_thumbnail?.()) {
      const picture = parseTakenThumbnail(taken);
      if (picture) {
        chain(() => thumbnails.store(workspace, picture.document, picture.hash, picture.png).catch(() => undefined));
      }
    }
  }

  /** The workspace's link ended here: its next start reads the host again. */
  forget(workspace: string): void {
    this.marked.delete(workspace);
    this.written.delete(workspace);
  }
}
