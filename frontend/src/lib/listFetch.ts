// A press on a workspace row whose list is not on this device (`specs/yccg-cloud` ux-notes 20.2,
// 20.13 A2): the list is fetched first, the row reads "Receiving..." after the delay, and an
// opening that does not end leaves one line under the workspace list until the next press. Pure
// and free of imports so the node tests run it; `hooks/useListFetch.ts` drives it.

/** The row stays as it is for this long (ms), as a document row's (20.2). */
export const LIST_DELAY_MS = 300;
/** A list with no answer for this long is not opened (ms). */
export const LIST_NO_ANSWER_MS = 30_000;

/** Why a list did not arrive (`cloud_not_opened`'s keys). */
export type ListFailure = "connection-lost" | "no-answer" | "refused" | "storage-full";

/** What one look at a running fetch finds. */
export interface ListFacts {
  /** The workspace's marker is in this browser's storage: its list is here. */
  here: boolean;
  /** The join's link ended or the room refused it. */
  refused: boolean;
  /** The device group's connection is down. */
  offline: boolean;
}

/** The list fetch of one workspace at a time. */
export class ListFetch {
  private running: { id: string; name: string; startedAt: number } | null = null;
  private failed: { id: string; name: string; why: ListFailure } | null = null;

  /** The workspace whose list is being fetched, "" when none. */
  get id(): string {
    return this.running?.id ?? "";
  }

  /** A press on `id`'s row: its fetch starts (a running one of another workspace gives way, and
   * the one that ran is handed back); the last failure's line goes. */
  press(id: string, name: string, now: number): string {
    const before = this.running && this.running.id !== id ? this.running.id : "";
    this.failed = null;
    if (this.running?.id !== id) {
      this.running = { id, name, startedAt: now };
    }
    return before;
  }

  /** One look: `opened` once the list is here, `failed` with the line's cause, else `wait`. */
  look(now: number, facts: ListFacts): "wait" | "opened" | "failed" {
    const run = this.running;
    if (!run) {
      return "wait";
    }
    if (facts.here) {
      this.running = null;
      return "opened";
    }
    const why: ListFailure | null = facts.refused
      ? "refused"
      : facts.offline
        ? "connection-lost"
        : now - run.startedAt >= LIST_NO_ANSWER_MS
          ? "no-answer"
          : null;
    if (why === null) {
      return "wait";
    }
    this.failed = { id: run.id, name: run.name, why };
    this.running = null;
    return "failed";
  }

  /** Whether `id`'s row reads "Receiving..." now (`aria-busy`). */
  receiving(id: string, now: number): boolean {
    return this.running?.id === id && now - this.running.startedAt >= LIST_DELAY_MS;
  }

  /** The failure under the workspace list, until the next press. */
  get failure(): { id: string; name: string; why: ListFailure } | null {
    return this.failed;
  }
}

/** Whether a workspace row whose list is not here is greyed "Not available offline" (20.3): its
 * room cannot be reached now. */
export function listUnavailable(facts: { listHere: boolean; reachable: boolean }): boolean {
  return !facts.listHere && !facts.reachable;
}
