// When the browser's store grew, eviction within the cap runs again (`specs/yccg-cloud` criterion
// 52 a, c2 fault 1 d): one run at a time, and growth during a run asks for one more run after it.
// Pure and free of imports so the node tests run it; `platform/browserWorkspaces.ts` calls it at
// each document write.

export class GrowthEviction {
  private running = false;
  private again = false;
  private readonly run: () => Promise<unknown>;

  constructor(run: () => Promise<unknown>) {
    this.run = run;
  }

  /** A document's stored bytes went from `before` to `after`; only growth runs the eviction. */
  grew(before: number, after: number): void {
    if (after <= before) {
      return;
    }
    if (this.running) {
      this.again = true;
      return;
    }
    this.running = true;
    void this.loop();
  }

  private async loop(): Promise<void> {
    do {
      this.again = false;
      await this.run().catch(() => undefined);
    } while (this.again);
    this.running = false;
  }
}
