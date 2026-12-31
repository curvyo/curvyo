// When a signed-in desktop whose start check got no answer asks the host for its session again
// (`specs/yccg-cloud` b3 UX third pass): when the Server row turns Connected, and while a dial of
// the cloud is refused with the session still unknown, with a back-off while the host gets no
// answer. Pure of the page: `tests/session_recheck.test.ts`.

import type { AccessView } from "./cloudAccess.ts";

/** The first and the longest wait between two checks that were asked because of a refusal (ms). */
export const RECHECK_MIN_MS = 2000;
export const RECHECK_MAX_MS = 60_000;

/** The wait after `failures` checks in a row that got no answer: doubles, capped. */
export function backoffMs(failures: number): number {
  // power-operator-ok: a back-off delay in ms, nothing is stored
  return Math.min(RECHECK_MAX_MS, RECHECK_MIN_MS * 2 ** Math.min(Math.max(failures, 0), 16));
}

export type ReachWord = "idle" | "reaching" | "reachable" | "unreachable";

export interface RecheckInput {
  desktop: boolean;
  /** The flag that this device held a session once (`readFlag`). */
  hadSession: boolean;
  /** The host answered `/api/me` for this cloud (signed in or out). */
  known: boolean;
  /** A check is running. */
  inFlight: boolean;
  reach: ReachWord;
  prevReach: ReachWord;
  /** A dial of the cloud was refused `login-required`. */
  refused: boolean;
  now: number;
  /** When the last check started, `null` if none yet. */
  lastAt: number | null;
  /** Checks in a row that got no answer. */
  failures: number;
}

/** Whether the desktop runs its start check again now. A device that never held a session, a
 * browser, a known session and a running check ask nothing. */
export function recheckDue(input: RecheckInput): boolean {
  if (!input.desktop || !input.hadSession || input.known || input.inFlight) {
    return false;
  }
  if (input.reach === "reachable" && input.prevReach !== "reachable") {
    return true;
  }
  return input.refused && (input.lastAt === null || input.now - input.lastAt >= backoffMs(input.failures));
}

/** The group's access while the session is unknown: the word stays, the sentence and the sign-in
 * button are not drawn (a refusal for want of a ticket is not yet a statement about the person). */
export function quietWhileUnknown<T extends AccessView | null | undefined>(access: T, unknown: boolean): T {
  if (!unknown || !access) {
    return access;
  }
  return { ...access, line: "", signInAgain: false };
}
