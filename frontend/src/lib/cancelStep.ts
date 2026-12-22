// What a press on Cancel of the New workspace form does (`specs/yccg-cloud` c1 UX pass 2, N4):
// Cancel after "not made" waits for the room's deletion (up to 15 s, more while the link is down),
// and the form gave no sign meanwhile, so it was pressed again. Pure and free of imports so the
// node tests run it.

/** `ignore`: a cancel is under way, the press is taken once. `wait`: an attempt exists, its room
 * is deleted first, so the form shows the progress words at once. `close`: nothing to undo. */
export function cancelStep(phase: string, hasAttempt: boolean): "ignore" | "wait" | "close" {
  if (phase === "cancelling") {
    return "ignore";
  }
  return hasAttempt ? "wait" : "close";
}
