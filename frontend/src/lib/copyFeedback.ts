// The Copy button's feedback (`specs/yccg-cloud/ux-notes.md` 5.1): after a copy the button shows
// `Check` and a hidden status says "Copied" for 2 s, then both go back.

/** How long the feedback stays (ms). */
export const COPIED_MS = 2000;

/** The timers the feedback uses (the browser's, or a test's). */
export interface Timers {
  setTimeout: (run: () => void, ms: number) => number;
  clearTimeout: (id: number | undefined) => void;
}

/** Shows the feedback with `set(true)` and takes it away after [`COPIED_MS`]; a new copy starts
 * the time again. `dispose` stops a pending timer (unmount). */
export function copyFeedback(set: (copied: boolean) => void, timers: Timers) {
  let timer: number | undefined;
  return {
    copied() {
      timers.clearTimeout(timer);
      set(true);
      timer = timers.setTimeout(() => set(false), COPIED_MS);
    },
    dispose() {
      timers.clearTimeout(timer);
    },
  };
}
