/**
 * The words of the Clip group of the Select bar (`specs/0067-clipping` UX notes 2.3, 2.6, 5.1).
 * The refusals come from the session as sentences; the tooltips are written here.
 */

/** What the Clip group shows (`WasmSession.clip_availability`). */
export interface ClipAvailabilityState {
  /** Two or more objects of the context are selected and the Select tool is active. */
  setClip: boolean;
  /** The selection holds a clip group. */
  releaseClip: boolean;
  /** Set clip's muted tooltip line, from the session. */
  note: string;
  /** The selection holds a clip group: the group refusals name Release clip. */
  holdsClipGroup: boolean;
}

export const NO_CLIP: ClipAvailabilityState = {
  setClip: false,
  releaseClip: false,
  note: "Select two or more objects.",
  holdsClipGroup: false,
};

export const SET_CLIP_NAME = "Set clip";
export const RELEASE_CLIP_NAME = "Release clip";
export const SET_CLIP_RULE = "The top object clips the others.";
export const RELEASE_CLIP_RULE = "Clip and content become separate objects.";
export const RELEASE_CLIP_DIMMED = "Select a clip group.";
/** The Export SVG… tooltip's line while the document holds a clip group (UX notes 5.1, P16). */
export const EXPORT_CLIP_LINE = "Some laser and cutter programs ignore clip paths.";

/** How long a refusal stays (8 s). */
export const CLIP_REFUSAL_MS = 8000;

/** Whether this is the desktop build (Ctrl+7 exists only there, UX notes 2.6). Read without the
 * host module, so plain-Node tests can load the files that use it. */
export const IS_DESKTOP: boolean =
  typeof globalThis !== "undefined" && "__TAURI_INTERNALS__" in globalThis;

/** Set clip's first tooltip line: with its key on desktop, none in the browser build (P5). */
export function setClipTitle(mac: boolean, desktop: boolean): string {
  return desktop ? `${SET_CLIP_NAME} (${mac ? "Cmd" : "Ctrl"}+7)` : SET_CLIP_NAME;
}

/** Ctrl+7 (Cmd+7): Set clip, matched by the typed "7" or the physical Digit7 key (AZERTY). */
export function isSetClipChord(event: KeyboardEvent, mac: boolean): boolean {
  const modifier = mac ? event.metaKey : event.ctrlKey;
  return modifier && !event.altKey && !event.shiftKey && (event.key === "7" || event.code === "Digit7");
}

/** Whether the current selection holds a clip group, as the last `clip_availability` read
 * said; `useClip` keeps it, the refusal texts read it. */
let selectionHoldsClip = false;

/** Records what the last read of the selection said (`useClip.refresh`). */
export function noteSelectionHoldsClip(holds: boolean): void {
  selectionHoldsClip = holds;
}

/** The hint of a group refusal (Boolean, Path, Offset, criterion 17): a selection with a clip
 * group names Release clip. */
export function groupsHint(holdsClipGroup: boolean = selectionHoldsClip): string {
  return holdsClipGroup ? "Release the clip or Ungroup first." : "Ungroup first.";
}
