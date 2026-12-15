// When a room or device group that the cloud refused (`login-required`, `account-disabled`, ...)
// asks again (`specs/yccg-cloud/ux-notes.md` 15.3 and 16.6): at window focus, every ten minutes, and
// at once when the page's session changed (a desktop sign-in readmits what a missing ticket
// refused: the ended link is dialled again with a ticket, no ten-minute wait). A refused link has
// ended, so the transport cannot redo it; the owner drops and resumes it when this says so.
// Pure of the page: `tests/accessAsk.test.ts`.

import { accessAskDue } from "./cloudAccess.ts";

/** One refused link's asking schedule; `tick` is called by the owner's timer. */
export class AccessAsk {
  private since: number | null = null;
  private focused = false;
  private sessionChanged = false;
  private readonly unsubscribe: () => void;

  /** `onSessionChange` is the page's session watch (`RelayCredentials.onSessionChange`). */
  constructor(onSessionChange: (listener: () => void) => () => void) {
    this.unsubscribe = onSessionChange(() => {
      this.sessionChanged = true;
    });
  }

  /** The window got the focus: the next tick asks if the link is refused. */
  focus(): void {
    this.focused = true;
  }

  /** Whether the owner asks again now: `refused` is whether the link is refused at this tick. A
   * session change is remembered until a refused link is seen, so one that arrives before the
   * refusal was noticed is not lost. */
  tick(refused: boolean, now: number): boolean {
    const focused = this.focused;
    this.focused = false;
    if (!refused) {
      this.since = null;
      return false;
    }
    const changed = this.sessionChanged;
    this.sessionChanged = false;
    if (this.since === null) {
      this.since = now;
      return changed;
    }
    if (changed || accessAskDue(this.since, now, focused)) {
      this.since = now;
      return true;
    }
    return false;
  }

  /** The owner is gone. */
  dispose(): void {
    this.unsubscribe();
  }
}
