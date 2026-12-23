// The opening of a cloud document that is not on this device (`specs/yccg-cloud` criterion 47,
// ux-notes 20.2): one at a time, the bytes first and then the switch, progress shown after a short
// delay, Cancel, and the four ways an opening does not end. Pure and free of imports so the node
// tests run it; `hooks/useCloudOpen.ts` drives it with the session and the tree.

/** The row stays as it is for this long before line 2 reads "Receiving..." (ms, **Proposal**). */
export const RECEIVING_DELAY_MS = 300;
/** An opening with no answer for this long is not opened (ms). */
export const NO_ANSWER_MS = 30_000;
/** How long the action slot shows a "not opened" alert (ms). */
export const NOT_OPENED_MS = 8_000;
/** How long a press on a row that is not here shows its reason (ms). */
export const NOT_HERE_MS = 3_000;
/** A link offline this long ends the opening as "the connection was lost" (ms): a cancel's
 * reconnect is shorter (**Proposal**). */
export const OFFLINE_GRACE_MS = 5_000;

/** A document being opened. */
export interface OpenTarget {
  document: string;
  path: string[];
  name: string;
}

/** What `workspace_fetch_progress` hands out (`null` for "" : not being fetched). */
export interface FetchProgress {
  done: boolean;
  shown: number | null;
  total: number | null;
}

/** Why an opening did not end (`cloud_not_opened`'s keys). */
export type NotOpenedWhy = "connection-lost" | "no-answer" | "storage-full" | "refused";

/** What one look at a running opening finds. */
export interface OpenFacts {
  progress: FetchProgress | null;
  /** The document's file is in this browser's storage now (its row is no longer away). */
  fileHere: boolean;
  /** The workspace's link is online. */
  online: boolean;
  /** The link ended or the server refused this device. */
  refused: boolean;
  /** Storing the document failed for want of space. */
  storageFull: boolean;
}

/** What a look decides. */
export type OpenOutcome =
  | { kind: "wait" }
  | { kind: "complete"; target: OpenTarget }
  | { kind: "failed"; target: OpenTarget; why: NotOpenedWhy };

/** How a row being received draws (the hook turns it into words). */
export interface ReceivingRow {
  document: string;
  /** Line 2 shows the progress (after the delay); `numbers` `null` for "Receiving...". */
  shown: boolean;
  numbers: [number, number] | null;
  /** The hidden status "Receiving Lid..." is due now (once, when line 2 first changes). */
  announce: boolean;
}

interface Running {
  target: OpenTarget;
  startedAt: number;
  /** The last moment progress moved. */
  movedAt: number;
  lastShown: number;
  announced: boolean;
  progress: FetchProgress | null;
  /** Since when the link is offline, `null` while online. */
  offlineAt: number | null;
}

/** One opening at a time. */
export class CloudOpening {
  private running: Running | null = null;

  /** The document being received, `null` when none. */
  get target(): OpenTarget | null {
    return this.running?.target ?? null;
  }

  /** A press on `target`: it starts receiving; the one that ran is handed back to be cancelled
   * (a new opening cancels the running one). A press on the one that runs changes nothing. */
  press(target: OpenTarget, now: number): OpenTarget | null {
    const before = this.running?.target ?? null;
    if (before?.document === target.document) {
      return null;
    }
    this.running = { target, startedAt: now, movedAt: now, lastShown: -1, announced: false, progress: null, offlineAt: null };
    return before;
  }

  /** Cancel (the button, Close workspace, another workspace): what ran, to be cancelled. */
  cancel(): OpenTarget | null {
    const before = this.running?.target ?? null;
    this.running = null;
    return before;
  }

  /** One look while an opening runs. */
  look(now: number, facts: OpenFacts): OpenOutcome {
    const run = this.running;
    if (!run) {
      return { kind: "wait" };
    }
    const shown = facts.progress?.shown ?? -1;
    if (facts.progress && (shown !== run.lastShown || facts.progress.done !== run.progress?.done)) {
      run.movedAt = now;
      run.lastShown = shown;
    }
    run.progress = facts.progress;
    run.offlineAt = facts.online ? null : (run.offlineAt ?? now);
    const target = run.target;
    if (facts.fileHere && (facts.progress === null || facts.progress.done)) {
      this.running = null;
      return { kind: "complete", target };
    }
    const why: NotOpenedWhy | null = facts.storageFull
      ? "storage-full"
      : facts.refused
        ? "refused"
        : run.offlineAt !== null && now - run.offlineAt >= OFFLINE_GRACE_MS
          ? "connection-lost"
          : now - run.movedAt >= NO_ANSWER_MS
            ? "no-answer"
            : null;
    if (why) {
      this.running = null;
      return { kind: "failed", target, why };
    }
    return { kind: "wait" };
  }

  /** How the receiving row draws now; `null` without an opening. Marks the status announced. */
  row(now: number): ReceivingRow | null {
    const run = this.running;
    if (!run) {
      return null;
    }
    const shown = now - run.startedAt >= RECEIVING_DELAY_MS;
    const p = run.progress;
    const numbers: [number, number] | null =
      p && p.shown !== null && p.total !== null ? [Math.min(p.shown, p.total), p.total] : null;
    const announce = shown && !run.announced;
    if (announce) {
      run.announced = true;
    }
    return { document: run.target.document, shown, numbers, announce };
  }
}

/** Whether a document that arrived opens by itself: not over new work the maker started in the
 * workspace's empty project meanwhile (20.2 "Nothing over new work"). */
export function opensOnArrival(facts: { emptyProjectAtPress: boolean; drewMeanwhile: boolean }): boolean {
  return !(facts.emptyProjectAtPress && facts.drewMeanwhile);
}

/** Where the focus goes after a late arrival opens (20.2): it stays on the pressed row, moves from
 * the canvas or the page body to the canvas, and never leaves a field (**Proposal**). */
export function focusAfterArrival(at: "row" | "canvas" | "body" | "elsewhere"): "row" | "canvas" | "stay" {
  return at === "row" ? "row" : at === "canvas" || at === "body" ? "canvas" : "stay";
}

/** Reads `workspace_fetch_progress`'s JSON; `null` for "" or another shape. */
export function parseProgress(json: string): FetchProgress | null {
  if (json === "") {
    return null;
  }
  try {
    const value = JSON.parse(json) as { done?: unknown; shown?: unknown; total?: unknown };
    return {
      done: value.done === true,
      shown: typeof value.shown === "number" ? value.shown : null,
      total: typeof value.total === "number" ? value.total : null,
    };
  } catch {
    return null;
  }
}
