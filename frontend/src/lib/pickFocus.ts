// Where the focus goes when the focused row of an open pick list leaves (`specs/0173` UX notes
// 5.5): the next row, else the previous one, else the button. Pure, so a test can hold it.

/** The id the focus moves to, or `null` for the list's button. `before` and `after` are the
 * row ids of the old and the new render, in order. */
export function focusAfterLoss(before: readonly string[], after: readonly string[], lost: string): string | null {
  const at = before.indexOf(lost);
  const keep = (id: string) => after.includes(id);
  const next = before.slice(at + 1).find(keep);
  if (next !== undefined) return next;
  return before.slice(0, Math.max(at, 0)).reverse().find(keep) ?? null;
}
