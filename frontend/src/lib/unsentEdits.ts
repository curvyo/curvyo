// Whether the open project has something unsent (`specs/yccg-cloud` criterion 51 f to j, Frage
// ft2d C, `ux-notes.md` 18.14): the one rule every reader of the unsaved state takes (the dirty
// cues, the File tab's check, `beforeunload`, the 0136 recovery copy). Pure and free of imports
// so the node tests run it.
//
// A document that is no cloud document keeps "any edit since the last save". A cloud document's
// edit is unsent while the room has not acknowledged it and no Save wrote it to this device;
// while the link is connected it counts for the cues only after the grace.

/** How long an edit of a connected cloud document may wait for the room's acknowledgement before
 * it shows as unsent (18.14, **Proposal**). */
export const UNSENT_GRACE_MS = 1000;

/** The bits of `workspace_unsent_facts` (`curvyo-editor-wasm` `workspace_state.rs`). */
export const FACT_CLOUD = 1;
export const FACT_ACKNOWLEDGED = 2;
export const FACT_ONLINE = 4;
export const FACT_SETTLED = 8;

/** `none`: nothing to ask about; `in-flight`: an edit of a connected cloud document waits for its
 * acknowledgement within the grace; `unsent`: the cues show and a trigger asks. */
export type UnsentKind = "none" | "in-flight" | "unsent";

/** What the rule remembers between reads: when the current wait for an acknowledgement began,
 * and the status line's last "In sync", which stays while an edit is in flight. */
export interface UnsentMemory {
  since: number | null;
  inSync: boolean;
}

export const initialUnsent: UnsentMemory = { since: null, inSync: false };

export interface UnsentRead {
  kind: UnsentKind;
  /** The project block's status line reads "In sync" (18.14 table). */
  inSync: boolean;
  memory: UnsentMemory;
}

/** One read at `now` (ms): `dirty` is the session's "edits since the last save", `facts` the
 * bits of `workspace_unsent_facts`. */
export function readUnsent(dirty: boolean, facts: number, memory: UnsentMemory, now: number): UnsentRead {
  if ((facts & FACT_CLOUD) === 0) {
    return { kind: dirty ? "unsent" : "none", inSync: false, memory: initialUnsent };
  }
  const acknowledged = (facts & FACT_ACKNOWLEDGED) !== 0;
  if (!dirty || acknowledged) {
    const inSync = acknowledged && (facts & FACT_SETTLED) !== 0;
    return { kind: "none", inSync, memory: { since: null, inSync } };
  }
  if ((facts & FACT_ONLINE) === 0) {
    return { kind: "unsent", inSync: false, memory: { since: null, inSync: false } };
  }
  const since = memory.since ?? now;
  if (now >= since + UNSENT_GRACE_MS) {
    return { kind: "unsent", inSync: false, memory: { since, inSync: false } };
  }
  return { kind: "in-flight", inSync: memory.inSync, memory: { since, inSync: memory.inSync } };
}

/** Whether an edit could be lost by a reload now, the grace included: what `beforeunload` and the
 * recovery copy count (18.14: they cannot wait). */
export function unsentAtRisk(dirty: boolean, facts: number): boolean {
  return dirty && ((facts & FACT_CLOUD) === 0 || (facts & FACT_ACKNOWLEDGED) === 0);
}

/** A trigger pressed while an edit is in flight waits, with nothing shown, until the room
 * acknowledged it (`go`) or its grace ended (`ask`); `read` reads the rule anew after each
 * `pause`. */
export async function waitForUnsent(read: () => UnsentKind, pause: () => Promise<void>): Promise<"go" | "ask"> {
  for (;;) {
    const kind = read();
    if (kind !== "in-flight") {
      return kind === "none" ? "go" : "ask";
    }
    await pause();
  }
}

/** What the rule reads of the editor's session (`WasmSession`). */
export interface UnsentSource {
  is_dirty(): boolean;
  workspace_unsent_facts(): number;
}

/** [`readUnsent`] of `session` (none without one). */
export function readSessionUnsent(session: UnsentSource | null | undefined, memory: UnsentMemory, now: number): UnsentRead {
  return session ? readUnsent(session.is_dirty(), session.workspace_unsent_facts(), memory, now) : readUnsent(false, 0, memory, now);
}

/** A pause of one tick of the wait for an acknowledgement (ms). */
export const UNSENT_POLL_MS = 50;

/** Whether a Discard still keeps edits of the open cloud document back after its action ran: the
 * action did not leave the document, so it opens again from its file and the room's content
 * (`specs/yccg-cloud` c1 fix round 11, UX pass 9 N42, **Proposal**). */
export function discardKeptBack(session: { workspace_discard_pending(): boolean } | null): boolean {
  return session?.workspace_discard_pending() ?? false;
}

/** After a Discard's action ran: opens the document `open` again when its session still keeps the
 * discarded edits back. A workspace switch the action only answered ends first, since it holds the
 * gate and usually replaces the document: an open beside it was refused, and its row marked as
 * damaged (c1 fix round 13, architect review 5 S11). */
export async function reopenKeptBack(steps: {
  switchEnds: () => Promise<void>;
  session: () => { workspace_discard_pending(): boolean } | null;
  open: () => readonly string[] | null;
  reopen: (path: string[]) => Promise<unknown>;
}): Promise<void> {
  await steps.switchEnds();
  const path = steps.open();
  if (path && discardKeptBack(steps.session())) {
    await steps.reopen([...path]);
  }
}
