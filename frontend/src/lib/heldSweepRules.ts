// The rules of what a browser finishes at its next start (`specs/yccg-cloud` c1, `ux-notes.md`
// 18.10 answer A4, architect review R1 and R4), pure and free of imports so the node tests run
// them; `heldSweep.ts` carries them out.

/** How long one run waits for a pending deletion's room to answer before it tries next start. */
export const SWEEP_DELETE_MS = 60_000;

/** One workspace this browser holds: its id and name. */
export interface HeldWorkspace {
  id: string;
  name: string;
}

/** The held workspaces step 5 never reached (A4): not named by the devices list at all (absent is
 * not "switched off", which is `on: false`), not running, not open, and this browser is an admin
 * of its room. */
export function unfinished(
  held: readonly HeldWorkspace[],
  listed: ReadonlySet<string>,
  busy: ReadonlySet<string>,
  isAdmin: (id: string) => boolean,
): HeldWorkspace[] {
  return held.filter((w) => !listed.has(w.id) && !busy.has(w.id) && isAdmin(w.id));
}

/** Where a pending deletion stands at one look: `done` once the room is gone (deleted now, or
 * the relay refused the session, so there is no room to delete), `send` when the session is
 * admitted and nothing was sent, `later` when this run gives up, else `wait`. */
export function deletionStep(look: { state: string; ended: string; sent: boolean; elapsed: number }): "done" | "send" | "wait" | "later" {
  if (look.ended === "deleted" || look.ended === "refused") {
    return "done";
  }
  if (look.elapsed >= SWEEP_DELETE_MS || look.ended !== "") {
    return "later";
  }
  if (!look.sent && look.state === "connected") {
    return "send";
  }
  return "wait";
}
