// What the opener's pairing block remembers when its pairing ends, and when the group's access
// alert stays quiet beside it (b2a, S5a and S5b). No words are here. Pure, so
// `tests/pairing_end.test.ts` covers it.

/** The view fields these steps read (`PairingView` without its other fields). */
export interface EndView {
  phase: string;
  problem?: string;
  reason?: "login-required";
}

/** `shown` with the reason of a pairing that ended because the cloud refused its group. The reason
 * is stored when the pairing ends and kept on every later view of it, so the panel does not read
 * it from the live access state, which clears when the abandoned group is read again. */
export function stampRefusal<T extends EndView>(shown: T, previous: EndView | null | undefined, refusedByCloud: boolean): T {
  if (shown.phase !== "failed") {
    return shown;
  }
  if (previous?.phase === "failed" && previous.reason !== undefined) {
    return { ...shown, reason: previous.reason };
  }
  return refusedByCloud && shown.problem === "not-added" ? { ...shown, reason: "login-required" } : shown;
}

/** Whether the group's access alert is shown without being announced: while this page's pairing
 * block is open, whatever step the pairing is in, because the block says the matter itself and
 * the alert is read once, when it first mounts (before the pairing is marked refused). */
export function accessAlertQuiet(openerBlock: EndView | null | undefined): boolean {
  return openerBlock !== null && openerBlock !== undefined;
}

/** Whether the group's access alert is drawn at all: not while this page's pairing block says that
 * the cloud refused the group, because that sentence is the one alert and the group's own line
 * ("choose Link to my account") has nothing to link yet (b3 UX second pass, C). */
export function accessAlertShown(openerBlock: EndView | null | undefined): boolean {
  return openerBlock?.reason !== "login-required";
}
