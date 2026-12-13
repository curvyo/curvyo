// "Delete from server" of a shared workspace (`specs/yccg-cloud` ux-notes 7.4 and 7.5): the
// states of the control and when a deleted workspace goes local. No words are here: every text
// comes from the session's share view or `curvyo-ui-core`.

/** Delete ignores presses for this long after the confirm opened (the Inline confirm's guard). */
export const DELETE_GUARD_MS = 400;
/** The server has this long to answer before the control says so and offers Try again. */
export const DELETE_ANSWER_MS = 30_000;

/** idle: the button; confirming: the Inline confirm; deleting: "Deleting..."; failed: the
 * failure line with Try again. */
export type DeletePhase = "idle" | "confirming" | "deleting" | "failed";

export interface DeleteState {
  phase: DeletePhase;
  /** The sentence under the control (a refusal or a failure), "" when none. */
  error: string;
  /** When the request went out (ms), `null` while none waits. */
  asked: number | null;
}

export const IDLE: DeleteState = { phase: "idle", error: "", asked: null };

/** The button was pressed: the confirm opens. */
export function openConfirm(state: DeleteState): DeleteState {
  return state.phase === "deleting" ? state : { phase: "confirming", error: "", asked: null };
}

/** Cancel or Escape: back to the button. A running deletion cannot be cancelled. */
export function cancel(state: DeleteState): DeleteState {
  return state.phase === "deleting" ? state : IDLE;
}

/** Whether a press of Delete counts: 400 ms after the confirm opened. */
export function guardPassed(openedAt: number, now: number): boolean {
  return now - openedAt >= DELETE_GUARD_MS;
}

/** The request was handed to the session: `refusal` is its sentence ("" when it went out). A
 * refusal keeps the confirm; a request that went out waits for the server. */
export function sent(state: DeleteState, refusal: string, now: number): DeleteState {
  if (refusal !== "") {
    return { phase: state.phase === "failed" ? "failed" : "confirming", error: refusal, asked: null };
  }
  return { phase: "deleting", error: "", asked: now };
}

/** The server did not answer within [`DELETE_ANSWER_MS`]. */
export function timedOut(state: DeleteState, now: number, text: string): DeleteState {
  if (state.phase !== "deleting" || state.asked === null || now - state.asked < DELETE_ANSWER_MS) {
    return state;
  }
  return { phase: "failed", error: text, asked: null };
}

/** The session's `delete.failed` sentence ("" while none): the server could not store it. */
export function answered(state: DeleteState, failure: string): DeleteState {
  if (state.phase !== "deleting" || failure === "") {
    return state;
  }
  return { phase: "failed", error: failure, asked: null };
}

/** Whether the deleted workspace goes local now: the device that asked at once, any other when
 * OK was pressed; never twice. */
export function wentLocal(deleted: { requested: boolean } | null, ok: boolean, done: boolean): boolean {
  if (deleted === null || done) {
    return false;
  }
  return deleted.requested || ok;
}

/** Whether this device asked for the deletion that arrived: not after the time-out showed the
 * failure, since then the device did not see the answer and takes the other devices' path (the
 * deleted alert with OK). */
export function askedHere(deleted: { requested: boolean } | null, phase: DeletePhase): boolean {
  return deleted !== null && deleted.requested && phase !== "failed";
}
