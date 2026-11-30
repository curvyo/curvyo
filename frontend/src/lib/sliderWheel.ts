/**
 * The mouse wheel on a slider (`specs/0168-slider-wheel/`): which key a notch stands for, when a
 * burst of notches ends, and when a slider cannot move. Pure: no DOM, the caller passes the wheel's
 * numbers, the slider's ARIA values and the timers. The wheel presses the slider's own arrow key,
 * so the step, the preview and the one commit are the slider's keyboard rules, not a second copy.
 */

/** The wheel distance of one notch, px: a delta at least this big, or smaller ones that add up to
 * it, make one step. */
export const NOTCH_PX = 30;
/** A burst of notches ends after this many milliseconds without one. */
export const BURST_IDLE_MS = 350;

const LINE_PX = 10;
const PAGE_PX = 300;

/** How Shift steps a slider: its PageUp key (ten steps) or its Shift+arrow (coarse grid). */
export type LargeStep = "page" | "shift";

/** The parts of a wheel event the rules read. */
export interface WheelInput {
  deltaX: number;
  deltaY: number;
  deltaMode: number;
  shiftKey: boolean;
}

/** The wheel's distance in px, negative for wheel up. Browsers turn Shift+wheel into a horizontal
 * scroll, so x is read then; a horizontal swipe without Shift is no notch (0). */
export function wheelDelta(input: WheelInput): number {
  const raw = input.deltaY !== 0 ? input.deltaY : input.shiftKey ? input.deltaX : 0;
  const factor = input.deltaMode === 1 ? LINE_PX : input.deltaMode === 2 ? PAGE_PX : 1;
  return raw * factor;
}

/** A key the wheel presses on the slider. */
export interface WheelKey {
  key: "ArrowUp" | "ArrowDown" | "PageUp" | "PageDown";
  shiftKey: boolean;
}

/** The key of one step: `direction` 1 is up (increase). Shift is the large step. */
export function keyFor(direction: 1 | -1, shift: boolean, large: LargeStep): WheelKey {
  if (shift && large === "page") {
    return { key: direction > 0 ? "PageUp" : "PageDown", shiftKey: false };
  }
  return { key: direction > 0 ? "ArrowUp" : "ArrowDown", shiftKey: shift };
}

/** The slider's `aria-valuenow`, `-min` and `-max`; `null` where it has none (a mixed value, an
 * open end). */
export interface RangeNow {
  now: number | null;
  min: number | null;
  max: number | null;
}

/** Whether a step in `direction` can change the value: false only at the end it points to. */
export function canMove(range: RangeNow, direction: 1 | -1): boolean {
  const { now, min, max } = range;
  if (now === null) {
    return true;
  }
  return direction > 0 ? max === null || now < max : min === null || now > min;
}

/** Whether the slider ignores the wheel: `aria-disabled` or `aria-readonly` is `"true"`. */
export function isInert(attributes: { disabled: string | null; readonly: string | null }): boolean {
  return attributes.disabled === "true" || attributes.readonly === "true";
}

/** What a burst does to the slider: the key goes down (`repeat` from the second press on, as a
 * held key) and, at the end of the burst, comes up once. */
export interface WheelSink {
  press: (key: WheelKey, repeat: boolean) => void;
  release: (key: WheelKey) => void;
}

/** The timers a burst waits with. */
export interface Timers {
  set: (callback: () => void, ms: number) => unknown;
  clear: (id: unknown) => void;
}

const REAL_TIMERS: Timers = {
  set: (callback, ms) => setTimeout(callback, ms),
  clear: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
};

/**
 * One slider's burst of notches: a held key in the slider's own terms. The first notch acts at
 * once; later ones need a full `NOTCH_PX` (a change of direction starts the sum afresh), at most
 * one step per event. Every notch keeps the burst alive; `BURST_IDLE_MS` after the last one the key
 * comes up, which is the slider's single commit (one undo step).
 */
export class WheelBurst {
  private direction: 1 | -1 = 1;

  private sum = 0;

  private pressed = 0;

  private last: WheelKey | null = null;

  private timer: unknown = null;

  private readonly sink: WheelSink;

  private readonly timers: Timers;

  private readonly idleMs: number;

  constructor(sink: WheelSink, timers: Timers = REAL_TIMERS, idleMs: number = BURST_IDLE_MS) {
    this.sink = sink;
    this.timers = timers;
    this.idleMs = idleMs;
  }

  /** One wheel event of `delta` px (negative is up). `canMove` says whether a step in a direction
   * changes the value; at the end nothing is pressed. */
  turn(delta: number, shift: boolean, large: LargeStep, canMove: (direction: 1 | -1) => boolean): void {
    const direction = delta < 0 ? 1 : -1;
    if (direction !== this.direction) {
      this.direction = direction;
      this.sum = 0;
    }
    this.sum += Math.abs(delta);
    if (this.pressed > 0) {
      this.rearm();
    }
    if (this.pressed > 0 && this.sum < NOTCH_PX) {
      return;
    }
    if (!canMove(direction)) {
      this.sum = 0;
      return;
    }
    const key = keyFor(direction, shift, large);
    this.sum = Math.min(Math.max(0, this.sum - NOTCH_PX), NOTCH_PX - 1);
    this.sink.press(key, this.pressed > 0);
    this.pressed += 1;
    this.last = key;
    this.rearm();
  }

  /** Ends the burst now (idle, or the slider goes away): the key comes up once. */
  end(): void {
    if (this.timer !== null) {
      this.timers.clear(this.timer);
      this.timer = null;
    }
    const key = this.last;
    this.last = null;
    this.pressed = 0;
    this.sum = 0;
    if (key) {
      this.sink.release(key);
    }
  }

  private rearm(): void {
    if (this.timer !== null) {
      this.timers.clear(this.timer);
    }
    this.timer = this.timers.set(() => this.end(), this.idleMs);
  }
}
