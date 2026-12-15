// A flag that turns on only after it was asked for 500 ms, so a fast answer shows no spinner
// (`specs/yccg-cloud/ux-notes.md` 16.5). Pure of the page: `tests/sessionsUx.test.ts`.

import type { Timers } from "./copyFeedback.ts";

/** How long a wait is silent before its spinner shows (ms). */
export const SPINNER_DELAY_MS = 500;

/** `update(true)` calls `set(true)` after [`SPINNER_DELAY_MS`] if `update(false)` has not come;
 * `update(false)` calls `set(false)` at once. `dispose` stops a pending timer. */
export function delayedFlag(set: (on: boolean) => void, timers: Timers) {
  let timer: number | undefined;
  return {
    update(on: boolean) {
      timers.clearTimeout(timer);
      timer = undefined;
      if (on) {
        timer = timers.setTimeout(() => set(true), SPINNER_DELAY_MS);
      } else {
        set(false);
      }
    },
    dispose() {
      timers.clearTimeout(timer);
    },
  };
}
