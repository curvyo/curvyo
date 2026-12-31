// While a return from the provider waits for the account's answer, the page asks again (`specs/
// yccg-cloud` b4b UX third pass, M3): a check that got no answer (a busy main thread, a wasm module
// still compiling) leaves the session unknown, and nothing else asks until the Share tab opens.
// The wait grows and is capped; the asking ends when the return was dealt with. Pure of the page:
// `tests/returnRecheck.test.ts`.

/** The first and the longest wait between two checks (ms). */
export const RETURN_RECHECK_MIN_MS = 1000;
export const RETURN_RECHECK_MAX_MS = 15_000;

/** The wait before the check after `attempts` checks that were asked: doubles, capped. */
export function returnRecheckWaitMs(attempts: number): number {
  // power-operator-ok: a back-off delay in ms, nothing is stored
  return Math.min(RETURN_RECHECK_MAX_MS, RETURN_RECHECK_MIN_MS * 2 ** Math.min(Math.max(attempts, 0), 16));
}

/** Whether a check is asked now: a return is pending (its fragment not yet dealt with) and the
 * account has not answered. */
export function returnRecheckDue(pending: boolean, answered: boolean): boolean {
  return pending && !answered;
}
