// The Machines tab's memory for the session (UX unify 4.2, 4.4): the unfolded row kept across
// tab switches, and the row whose Name field opens next. Pure, so the tests load it without a
// bundler.

/** The row the tab shows unfolded, kept while the tab is away (module state, the session). */
let remembered: string | null = null;
/** The row whose Name field opens on its next render ("+ Machine", Duplicate). */
let nameRequest: string | null = null;

/** Keeps `id` (or none) as the unfolded row for the next visit. */
export function rememberOpen(id: string | null): void {
  remembered = id;
}

/** The unfolded row kept from the last visit. */
export function rememberedOpen(): string | null {
  return remembered;
}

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

/** The row the tab opens with: the "…" request of the Document tab, else the kept row, each only
 * while it is still listed in `rows`. */
export function openOnEntry(requested: string | null, kept: string | null, rows: readonly string[]): string | null {
  if (requested !== null && rows.includes(requested)) return requested;
  return kept !== null && rows.includes(kept) ? kept : null;
}

/** Whether a family section shows folded: as the maker set it, else unfolded when it is the
 * active page's family or holds the open row. */
export function sectionFolded(
  set: boolean | undefined,
  active: boolean,
  rows: readonly string[],
  open: string | null,
): boolean {
  if (set !== undefined) return set;
  return !(active || (open !== null && rows.includes(open)));
}

/** The row the "…" of the Document tab asked to open, across the tab switch. */
let rowRequest: string | null = null;

/** Asks the tab to open the row `id` with its name focused ("…", UX unify 4.1); `null` asks
 * for none (a page copy with no record). */
export function requestRow(id: string | null): void {
  rowRequest = id;
}

/** The row the "…" asked to open, the request kept. */
export function requestedRow(): string | null {
  return rowRequest;
}

/** Whether the "…" asked for row `id`; the request is used up. */
export function takeRowRequest(id: string): boolean {
  if (rowRequest !== id) return false;
  rowRequest = null;
  return true;
}
