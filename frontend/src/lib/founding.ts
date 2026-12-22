// The founding of this browser's own device group (`specs/yccg-cloud/ux-notes.md` 17.7, criterion
// 32d): what each look at the new group says to do, why it could not be started, how it ended and
// what takes the focus then. Pure, so `tests/startOver.test.ts` covers it without a bundler.

/** How long the founding waits for the account's own answer to name the new group (ms). */
export const LINK_READ_MS = 5_000;

/** The founding is over when the link is confirmed and the account's answer names a group: only
 * then the button could not flash back (it shows while `linked_group` is `null`). */
export function foundingLinked(linkedGroup: string | null | undefined, elapsedMs: number): boolean {
  return typeof linkedGroup === "string" || elapsedMs >= LINK_READ_MS;
}

/** Why the new group could not be started. */
export type NotStarted = "not-connected" | "timeout" | "store" | "keys";

/** How long the founding may wait for the group's first connection, and the link's answer (ms). */
export const FOUND_MS = 30_000;

/** What one look at the founding group says to do. */
export function foundStep(f: { online: boolean; refused: boolean; elapsedMs: number }): "wait" | "online" | "fail" {
  if (f.online) {
    return "online";
  }
  return f.refused || f.elapsedMs >= FOUND_MS ? "fail" : "wait";
}

/** The reason of a founding that ended without an answer: the cloud refused the group or the
 * session ended (`store`), no connection (`not-connected`), or no answer in time (`timeout`). A
 * failed local write is `keys`, the browser's own failure, not the cloud's. */
export function foundReason(f: { refused: boolean; reach: string }): NotStarted {
  if (f.refused) {
    return "store";
  }
  return f.reach === "unreachable" ? "not-connected" : "timeout";
}

/** What the link's answer after the founding means: only `done` is the new group's account link. */
export function linkedByFounding(word: string): boolean {
  return word === "done";
}

/** What founding the browser's new group ended with: its first connection is up and its keys are
 * stored (`started`), this browser holds a group already, or why it could not start. */
export type FoundResult = { kind: "started" } | { kind: "has-group" } | { kind: "failed"; reason: NotStarted };

/** The result of a founding whose first connection is up: `started` only when the group's keys and
 * files are stored here (a failed write sends no `Link`, so the account never names a group this
 * browser cannot open after a reload). */
export function foundResult(stored: boolean): FoundResult {
  return stored ? { kind: "started" } : { kind: "failed", reason: "keys" };
}

/** Whether a retry waits again for the group an earlier founding made: it is still attached and the
 * cloud did not refuse it. A refused genesis made no room, so that group is dropped and founded anew. */
export function reuseFounded(f: { kept: boolean; attached: boolean; refused: boolean }): boolean {
  return f.kept && f.attached && !f.refused;
}

/** How the founding of the new group ended, for the focus: it held a group already, its step
 * failed, the link answered with `word`, or the link did not answer in time. */
export type FoundingEnd =
  | { kind: "has-group" }
  | { kind: "failed" }
  | { kind: "linked"; word: string }
  | { kind: "no-answer" };

/** What takes the focus once the hold ends: a failed step the retry button; a confirmed link Make a
 * recovery code (the first thing to do in the new group); a lost founding (`linked-account`) Leave
 * my devices; any other answer the Link row, which shows its refusal; nothing else. One choice per end, so no later assignment can override an earlier one
 * (UX review b4b third pass, M1). */
export function focusAfterFounding(end: FoundingEnd): string {
  switch (end.kind) {
    case "failed":
      return "[data-start-empty]";
    case "linked":
      if (linkedByFounding(end.word)) {
        return "[data-recovery-open]";
      }
      // Lost to another browser: no Link row button; Leave my devices is the way on (UX review
      // b4b pass 4, minor 1).
      return end.word === "linked-account" ? "[data-leave-own]" : "[data-account-link]";
    default:
      return "";
  }
}
