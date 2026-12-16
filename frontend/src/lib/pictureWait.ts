/**
 * The wait before an adjusted picture is made again (`specs/cb8k-image-sharpen` criterion 30):
 * a changed adjustment value is written at once, and the picture on the canvas and in Before and
 * after is recomputed 1000 ms after the last change; a change inside the wait restarts it. While it
 * waits the host's ticks do not run, so the last made picture stays. The timer is injected, so a
 * test runs it on a fake clock.
 */

/** The wait after the last changed value (customer review of PR #703: 1500 ms, then 1000 ms on 2026-12-15). */
export const PICTURE_WAIT_MS = 1000;

/** One wait shared by the Adjustments group (which defers and releases it) and the host's ticks
 * (which do not run while it waits and start again when it ends). */
export class PictureWait {
  private timer: number | null = null;
  private readonly listeners = new Set<() => void>();
  private readonly setTimer: (fire: () => void, ms: number) => number;
  private readonly clearTimer: (timer: number) => void;

  constructor(setTimer: (fire: () => void, ms: number) => number, clearTimer: (timer: number) => void) {
    this.setTimer = setTimer;
    this.clearTimer = clearTimer;
  }

  /** Whether a recompute waits. */
  get waiting(): boolean {
    return this.timer !== null;
  }

  /** A changed value: the recompute waits 1000 ms from now (a running wait starts again). */
  defer(): void {
    if (this.timer !== null) this.clearTimer(this.timer);
    this.timer = this.setTimer(() => {
      this.timer = null;
      for (const listener of this.listeners) listener();
    }, PICTURE_WAIT_MS);
  }

  /** A change that recomputes at once (a preset pick, a step switched on or off): the wait ends
   * without its call; the change's own sync starts the ticks. */
  now(): void {
    if (this.timer !== null) this.clearTimer(this.timer);
    this.timer = null;
  }

  /** Calls `listener` when a wait runs out; returns the unsubscribe. */
  onEnd(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }
}

/** What a command of the Adjustments group does to the wait (plan P14): "wait" for a changed
 * value, "now" for a change that recomputes at once, "keep" for one that changes no picture. */
export type PictureOnChange = "wait" | "now" | "keep";

/** The Adjustments group's commands and their effect on the wait. */
export const PICTURE_ON_CHANGE = {
  pickPreset: "now",
  setDither: "now",
  editDitherField: "wait",
  setStrength: "wait",
  holdStrength: "wait",
  cancelStrength: "keep",
  addStep: "now",
  editField: "wait",
  setEnabled: "now",
  move: "now",
  moveTo: "now",
  stretch: "wait",
  remove: "now",
  addCurvePoint: "wait",
  moveCurvePoint: "wait",
  removeCurvePoint: "wait",
  straightenCurve: "wait",
  setChannelPreset: "wait",
  openCrop: "keep",
  copyAdjustments: "keep",
  pasteAdjustments: "now",
  makeEditable: "now",
  restoreOriginal: "now",
  ownAdjustments: "now",
  followOriginal: "now",
  // `specs/cb8k` slice 4: opening another picture row, or the pointer's jump, switches the picture.
  setPictureRowOpen: "now",
  showInOperations: "now",
} as const satisfies Record<string, PictureOnChange>;

/** A view that holds an adjusted picture (the Before and after pane's): while `hold` (the picture
 * waits and the view's own commands did nothing) the last one is kept and nothing is read, so a
 * burst of changes builds no picture in between; the sync at the end of the wait reads it again. */
export function viewWhileWaiting<T>(hold: boolean, last: { current: T | undefined }, read: () => T): T {
  if (hold && last.current !== undefined) return last.current;
  last.current = read();
  return last.current;
}
