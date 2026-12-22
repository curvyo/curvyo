// New workspace as one session per attempt, in the order of `ux-notes.md` 18.10 answer A4
// (`specs/yccg-cloud` c1): the ids are drawn once, the epoch key is stored before the socket
// opens, the local record, document and index follow only once the relay stored the first
// snapshot, the devices-list entry comes last, a retry drives the same session and Cancel stops
// the attempt and deletes an admitted room. Every effect is injected, so the order is a test;
// "made" is said only once the outcome is known stored. No imports, no UI text: the reasons are
// words `cloud_list_not_made` turns into sentences.

/** Why nothing was made (18.4); the words are `cloud_list_not_made`'s reasons. */
export type NotMadeReason = "no-answer" | "cloud-full" | "login-required" | "account-disabled" | "storage-full" | "refused";

/** How long Create waits for the relay's verdict before it says "did not answer in time". */
export const MAKE_TIMEOUT_MS = 30_000;
/** How often the verdict is looked at (ms). */
export const VERDICT_POLL_MS = 100;
/** How long Cancel waits for the relay to admit the session again and to say `Deleted`. */
export const DELETE_TIMEOUT_MS = 15_000;

/** What `workspace_make_verdict` says. */
export type Verdict = "waiting" | "stored" | "cloud-full" | "login-required" | "account-disabled" | "refused";

export type MakeResult = { kind: "made"; workspace: string; document: string } | { kind: "not-made"; reason: NotMadeReason };

/** How Cancel ended: nothing of the attempt is left (`clean`), or the room could not be deleted
 * now and what deletes it at the next start is kept (`kept`). */
export type CancelResult = "clean" | "kept";

/** The room's link as Cancel's deletion sees it (one background runner of the page). */
export interface RoomLink {
  /** The session is admitted and caught up now. */
  connected(): boolean;
  /** Dial again at once (the link was down). */
  reconnect(): void;
  /** Sends `DeleteRoom`; `false` when the session refused to send it (offline, not admin). */
  requestDelete(): boolean;
  /** The relay said `Deleted`. */
  deleted(): boolean;
  /** The relay refused the deletion (`delete_failed`). */
  failed(): boolean;
}

/** Deletes the room of `link` (the admin's right, ADR 17n3 decision 7): dials again when the link
 * is down, sends `DeleteRoom` once admitted, and waits for the relay's `Deleted`; `false` when it
 * was refused or did not come within [`DELETE_TIMEOUT_MS`]. */
export async function deleteRoomOf(link: RoomLink, clock: { sleep(ms: number): Promise<void>; now(): number }): Promise<boolean> {
  const started = clock.now();
  let sent = false;
  let dialled = false;
  while (clock.now() - started < DELETE_TIMEOUT_MS) {
    if (link.deleted()) {
      return true;
    }
    if (sent && link.failed()) {
      return false;
    }
    if (!sent && link.connected()) {
      sent = link.requestDelete();
    } else if (!sent && !dialled) {
      dialled = true;
      link.reconnect();
    }
    await clock.sleep(VERDICT_POLL_MS);
  }
  return link.deleted();
}

/** The effects of one attempt; each is one wasm or host call of the page. */
export interface MakeDeps {
  random(length: number): Uint8Array;
  hex(bytes: Uint8Array): string;
  sleep(ms: number): Promise<void>;
  now(): number;
  /** Builds the share in memory with the caller's ids (`WasmWorkspaceShare` with one empty
   * document "Untitled") and starts the session that holds the genesis; nothing is dialled. */
  start(workspace: Uint8Array, document: Uint8Array, name: string): Promise<void>;
  /** Stores the session's epoch key (`room:<id>`) before the socket opens; `false` when the
   * store refused it. */
  storeKey(): Promise<boolean>;
  /** Opens the socket (the background runner starts driving the session). */
  connect(): Promise<void>;
  verdict(): Verdict;
  /** Create again: the same session reconnects and asks for the snapshot again. */
  retry(): void;
  /** The relay admitted this session's room at least once (it exists on the server since then,
   * whatever the link's state now); any Cancel after it deletes the room. */
  admitted(): boolean;
  /** The local record `w|<id>`, the document and the marker index; `false` when the store is
   * full. Done once, after the verdict `stored`. */
  commit(): Promise<boolean>;
  /** The group's devices become members, then the devices-list entry, then the first summary. */
  finish(): Promise<void>;
  /** Deletes the admitted room and waits for the relay's `Deleted` ([`deleteRoomOf`]); `false`
   * when it was not confirmed. */
  deleteRoom(): Promise<boolean>;
  /** Ends the session and removes every record of this attempt on this browser: `room:<id>`,
   * the marker, `w|<id>`, the document and the index. With `keepForDeletion` the key and the
   * marker stay, marked for deletion at the next start, and everything else goes. */
  discard(keepForDeletion: boolean): Promise<void>;
}

/** One New workspace attempt: Create is `run`, Create after "not made" is `run` again. */
export class NewWorkspaceAttempt {
  readonly workspace: string;
  readonly document: string;
  private readonly workspaceBytes: Uint8Array;
  private readonly documentBytes: Uint8Array;
  private started = false;
  private keyStored = false;
  private committed = false;
  private finished = false;
  private over = false;
  /** The `run` in flight, so Cancel waits for it before it deletes and discards. */
  private running: Promise<MakeResult> | null = null;

  private readonly deps: MakeDeps;
  readonly name: string;

  constructor(deps: MakeDeps, name: string) {
    this.deps = deps;
    this.name = name;
    // Step 1: both ids are drawn once and kept until Done or Cancel.
    this.workspaceBytes = deps.random(16);
    this.documentBytes = deps.random(16);
    this.workspace = deps.hex(this.workspaceBytes);
    this.document = deps.hex(this.documentBytes);
  }

  /** Create, or Create again after "not made". */
  run(): Promise<MakeResult> {
    if (this.running) {
      return this.running;
    }
    const running = this.steps().finally(() => {
      this.running = null;
    });
    this.running = running;
    return running;
  }

  private async steps(): Promise<MakeResult> {
    const { deps } = this;
    const cancelled: MakeResult = { kind: "not-made", reason: "refused" };
    if (this.over) {
      return cancelled;
    }
    if (!this.started) {
      try {
        await deps.start(this.workspaceBytes, this.documentBytes, this.name);
      } catch {
        // Nothing was dialled: the next Create starts again.
        return this.over ? cancelled : this.fail("refused");
      }
      this.started = true;
      if (this.over) {
        return cancelled;
      }
    }
    // Step 2: one session; the key is stored before the socket opens.
    if (!this.keyStored) {
      const stored = await deps.storeKey();
      if (this.over) {
        return cancelled;
      }
      if (!stored) {
        return this.fail("storage-full");
      }
      this.keyStored = true;
      await deps.connect();
      if (this.over) {
        return cancelled;
      }
    } else if (!this.committed) {
      deps.retry();
    }
    // Step 3: the snapshot's verdict.
    if (!this.committed) {
      const verdict = await this.wait();
      if (this.over) {
        return cancelled;
      }
      if (verdict !== "stored") {
        return this.fail(verdict === "waiting" ? "no-answer" : verdict);
      }
      // Step 4: the local record, the document and the marker files.
      const committed = await deps.commit();
      if (this.over) {
        return cancelled;
      }
      if (!committed) {
        return this.fail("storage-full");
      }
      this.committed = true;
    }
    // Step 5: the devices-list entry last, then the first summary. From here the workspace is
    // made: Cancel no longer undoes it.
    if (!this.finished) {
      this.finished = true;
      this.over = true;
      await deps.finish();
    }
    this.over = true;
    return { kind: "made", workspace: this.workspace, document: this.document };
  }

  /** Cancel while making or after a failure: the attempt in flight stops writing, an admitted
   * room is deleted (the admin's right), then nothing of this attempt stays on this browser; a
   * room whose deletion was not confirmed keeps its key and marker for the next start. */
  async cancel(): Promise<CancelResult> {
    if (this.finished) {
      return "clean";
    }
    this.over = true;
    await this.running?.catch(() => undefined);
    if (this.finished || !this.started) {
      return "clean";
    }
    // A room the relay has not answered for yet may still be made after the Cancel: its deletion
    // is kept for the next start, which deletes it or learns it was never made (c1 fix round 8,
    // N33).
    const unanswered = this.keyStored && this.deps.verdict() === "waiting";
    const deleted = this.deps.admitted() ? await this.deps.deleteRoom() : !unanswered;
    await this.deps.discard(!deleted);
    return deleted ? "clean" : "kept";
  }

  private async wait(): Promise<Verdict> {
    const { deps } = this;
    const started = deps.now();
    for (;;) {
      const verdict = deps.verdict();
      if (this.over || verdict !== "waiting" || deps.now() - started >= MAKE_TIMEOUT_MS) {
        return verdict;
      }
      await deps.sleep(VERDICT_POLL_MS);
    }
  }

  private fail(reason: NotMadeReason): MakeResult {
    return { kind: "not-made", reason };
  }
}
