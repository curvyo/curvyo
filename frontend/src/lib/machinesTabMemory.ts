// The Machines tab's requests across a render or a tab switch (UX unify 4.2, 4.4): the row
// whose Name field opens next and the row the "…" of the Document tab asked for. Every machine
// row is unfolded (customer 2026-11-29), so nothing else is kept. Pure, so the tests load it
// without a bundler.

/** The row whose Name field opens on its next render ("+ Machine", Duplicate). */
let nameRequest: string | null = null;

/** Asks the row `id` to open its Name field on its next render. */
export function requestName(id: string): void {
  nameRequest = id;
}

/** Whether row `id` was asked to open its Name field, the request kept (a render may repeat). */
export function nameRequested(id: string): boolean {
  return nameRequest === id;
}

/** Whether row `id` was asked to open its Name field; the request is used up. */
export function takeNameRequest(id: string): boolean {
  if (nameRequest !== id) return false;
  nameRequest = null;
  return true;
}

/** Whether a family section shows folded: as the maker set it, else unfolded when it is the
 * active page's family or holds the row the "…" asked for. */
export function sectionFolded(
  set: boolean | undefined,
  active: boolean,
  rows: readonly string[],
  requested: string | null,
): boolean {
  if (set !== undefined) return set;
  return !(active || (requested !== null && rows.includes(requested)));
}

/** The row the "…" of the Document tab asked to open, across the tab switch. */
let rowRequest: string | null = null;

/** Asks the tab to show the row `id` with its name focused ("…", UX unify 4.1); `null` asks
 * for none (a page copy with no record). */
export function requestRow(id: string | null): void {
  rowRequest = id;
}

/** The row the "…" asked for, the request kept. */
export function requestedRow(): string | null {
  return rowRequest;
}

/** Whether the "…" asked for row `id`; the request is used up. */
export function takeRowRequest(id: string): boolean {
  if (rowRequest !== id) return false;
  rowRequest = null;
  return true;
}
