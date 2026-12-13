// View only: a project made with a newer Curvyo that uses a `readonly` feature this build does
// not know (ADR dqvc decision 3; `docs/guides/format-features.md`, "UX notes: view only and
// refusal"). The session says why; these are the words. Pure, so `tests/viewOnly.test.ts` covers it.

/** Why the document is view only: the feature as the file names it, and the release that has it. */
export interface ViewOnlyNotice {
  feature: string;
  since: string | null;
}

/** Reads what `view_only_notice` returns; `null` for an empty text (not view only). */
export function parseViewOnly(json: string): ViewOnlyNotice | null {
  if (json === "") {
    return null;
  }
  const value = JSON.parse(json) as { feature?: unknown; since?: unknown };
  if (typeof value.feature !== "string") {
    return null;
  }
  return { feature: value.feature, since: typeof value.since === "string" ? value.since : null };
}

/** The persistent line of the canvas notice slot (UX notes §2, file). */
export function viewOnlyLine(notice: ViewOnlyNotice, shared: boolean): string {
  const uses = notice.since === null ? `uses ${notice.feature}` : `uses ${notice.feature}, new in Curvyo ${notice.since}`;
  return shared
    ? `Shared from a newer Curvyo (${uses}). Editing is off so nothing is lost.`
    : `Made with a newer Curvyo (${uses}). Editing and saving are off so nothing is lost.`;
}

/** The muted reason line of the disabled Save and Save as (UX notes §3). */
export const VIEW_ONLY_SAVE_REASON = "Made with a newer Curvyo. Saving is off.";

/** The refusal of a key that would edit or save (UX notes §3, 8 s). */
export const VIEW_ONLY_REFUSAL = "View only: made with a newer Curvyo.";

/** How long the refusal shows. */
export const VIEW_ONLY_REFUSAL_MS = 8000;

/** The tooltip of a disabled Save: its own words, then the reason (UX notes §3). */
export function viewOnlySaveTooltip(tooltip: string): string {
  return `${tooltip}\n${VIEW_ONLY_SAVE_REASON}`;
}

/** The muted reason line of the inert History row actions: apply and clone (UX notes §3). */
export const VIEW_ONLY_EDIT_REASON = "Made with a newer Curvyo. Editing is off.";

/** The tooltip of an inert History row action: its own words, then the reason. */
export function viewOnlyEditTooltip(tooltip: string): string {
  return `${tooltip}\n${VIEW_ONLY_EDIT_REASON}`;
}
