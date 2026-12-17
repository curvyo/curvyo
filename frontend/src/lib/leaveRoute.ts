// What Leave my devices does (UX review b4b pass 5, M2): a group the server deleted or removed
// has no room to talk to, so Leave takes no server step and only forgets the group here, like OK
// on its alert. Pure, so the page's press handler and the recovery code's wait stay thin.

/** `local`: forget the group here, no server step; `recovery-first`: the last device takes the
 * recovery code out, then leaves; `plain`: the ordinary Leave. */
export type LeaveRoute = "local" | "recovery-first" | "plain";

export function leaveRoute(facts: { deleted: boolean; removed: boolean; recoveryRows: number }): LeaveRoute {
  if (facts.deleted || facts.removed) {
    return "local";
  }
  return facts.recoveryRows > 0 ? "recovery-first" : "plain";
}

/** What one look at the recovery code's removal before a Leave says: `gone` when the room was
 * deleted or removed meanwhile (nothing will ever be acknowledged: the Leave goes on locally),
 * `done` when every write reached the relay, `fail` after the limit, else `wait`. */
export function settleStep(facts: { settled: boolean; gone: boolean; elapsedMs: number; limitMs: number }): "wait" | "done" | "gone" | "fail" {
  if (facts.gone) {
    return "gone";
  }
  if (facts.settled) {
    return "done";
  }
  return facts.elapsedMs >= facts.limitMs ? "fail" : "wait";
}
