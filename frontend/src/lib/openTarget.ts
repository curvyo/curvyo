// Which workspace the page's unaimed host commands write to (`specs/yccg-cloud` c1 fix round 5,
// UX pass 5 N20). A host command without a `workspace` argument writes to the workspace open at
// the moment it runs; the open session's marker, index, tree steps and written files are queued
// on its write chain and run later. Once the open workspace is being let go, such a write would
// land in the next workspace (its marker named the other room, its index lost its documents), so
// every queued write carries a ticket from the moment it was queued and runs only while that
// ticket still holds. Pure and free of imports so the node tests run it.

/** The tickets of the page's open workspace. */
export class OpenTarget {
  private epoch = 0;
  private leaving = 0;
  private waiting: ((ticket: number) => void)[] = [];

  /** The ticket of a write queued now; `null` while the open workspace is being let go. */
  ticket(): number | null {
    return this.leaving > 0 ? null : this.epoch;
  }

  /** Whether a write queued with `ticket` may run now: the workspace it was queued for is still
   * the open one and is not being let go. */
  holds(ticket: number | null): boolean {
    return ticket !== null && this.leaving === 0 && ticket === this.epoch;
  }

  /** The open workspace is being let go (another opens, or it closes): every ticket handed out
   * so far stops holding, and none is handed out until the returned `done` is called. */
  leave(): () => void {
    this.epoch += 1;
    this.leaving += 1;
    let ended = false;
    return () => {
      if (!ended) {
        ended = true;
        this.leaving -= 1;
        if (this.leaving === 0) {
          for (const resolve of this.waiting.splice(0)) {
            resolve(this.epoch);
          }
        }
      }
    };
  }

  /** The ticket of the open workspace once no open or close runs (at once when none does): what
   * is read of "the workspace open now" before that may be another one's (c1 fix round 12, N47). */
  settled(): Promise<number> {
    return this.leaving === 0 ? Promise.resolve(this.epoch) : new Promise((resolve) => this.waiting.push(resolve));
  }
}

/** The page's one open workspace. */
export const openTarget = new OpenTarget();
