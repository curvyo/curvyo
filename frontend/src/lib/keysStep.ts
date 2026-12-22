// The keys step's accessible description (`specs/yccg-cloud` `ux-notes.md` 18.5, Frage dfq7 B).
// Pure, so `tests/c1_fix10.test.ts` covers it.

/** Make a recovery code's `aria-description`: the reason, and while the button is greyed 17.3's
 * cause after it, in that order. */
export function keysDescription(reason: string, greyCause: string): string {
  return greyCause === "" ? reason : `${reason} ${greyCause}`;
}
