// The idle timer of a text field that keeps a local draft (`specs/0170-qr-studio` review of #574): typing
// regenerates nothing per key, the draft is written on blur, on Enter and once the maker has paused.

/** How long no typing counts as a pause (the draft is written then). */
export const TYPING_IDLE_MS = 400;

/** The timer functions the idle commit needs; the browser's by default, a fake in tests. */
export interface Clock {
  set: (run: () => void, ms: number) => unknown;
  clear: (handle: unknown) => void;
}

const BROWSER: Clock = {
  set: (run, ms) => globalThis.setTimeout(run, ms),
  clear: (handle) => globalThis.clearTimeout(handle as ReturnType<typeof setTimeout>),
};

/** One pending write: every keystroke pushes it back, a blur or Enter runs it at once. */
export class IdleCommit {
  private handle: unknown = null;
  private readonly clock: Clock;
  private readonly ms: number;

  constructor(clock: Clock = BROWSER, ms: number = TYPING_IDLE_MS) {
    this.clock = clock;
    this.ms = ms;
  }

  /** Runs `run` after a pause of `ms`; a call before that replaces the earlier one. */
  schedule(run: () => void): void {
    this.cancel();
    this.handle = this.clock.set(() => {
      this.handle = null;
      run();
    }, this.ms);
  }

  /** Drops the pending write (Escape, or the field left). */
  cancel(): void {
    if (this.handle !== null) {
      this.clock.clear(this.handle);
      this.handle = null;
    }
  }

  /** Whether a write waits. */
  get pending(): boolean {
    return this.handle !== null;
  }
}

/** What a draft has to write: nothing when it equals what is stored, else the draft. */
export function draftToWrite(draft: string, stored: string): string | null {
  return draft === stored ? null : draft;
}
