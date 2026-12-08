/**
 * The Safe range slider's arithmetic (`specs/hhhm-cnc-materials` criterion 12, UX 7.2). No React, so
 * node tests can check it.
 */

/** The position (px) of `percent` on a track `width` px wide. */
export const safePosition = (percent: number, width: number) => (percent / 100) * width;

/** The percent at `x` px on a track `width` px wide, snapped to steps of 5 (criterion 12). */
export const safeAtPosition = (x: number, width: number) => Math.min(100, Math.max(0, Math.round((x / width) * 20) * 5));

/** The position a key gives: arrows 5, Page Up and Down 25, Home 0, End 100; `null` for another key. */
export function safeAfterKey(value: number, key: string): number | null {
  const clamp = (n: number) => Math.min(100, Math.max(0, n));
  switch (key) {
    case "ArrowLeft":
    case "ArrowDown":
      return clamp(value - 5);
    case "ArrowRight":
    case "ArrowUp":
      return clamp(value + 5);
    case "PageDown":
      return clamp(value - 25);
    case "PageUp":
      return clamp(value + 25);
    case "Home":
      return 0;
    case "End":
      return 100;
    default:
      return null;
  }
}
