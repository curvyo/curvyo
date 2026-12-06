/**
 * The words of copy, paste and duplicate on the canvas (`specs/0175-editing-basics` UX notes
 * sections 6 and 8). The sentences about what was skipped or refused are made in Rust
 * (`curvyo-ui-core`'s `clipboard_text`) and come back with a notice; only the sentences the page
 * itself raises are here.
 */

/** A copy whose marker write was rejected: the in-app copy was forgotten (criterion 13). */
export const COPY_FAILED_NOTICE = "Could not copy. Nothing is on the clipboard from this copy.";

/** The key hint of Ctrl+C or Ctrl+D with nothing selected (criteria 8, 29). */
export const NOTHING_SELECTED_HINT = "Nothing selected.";

/** How long a status notice stays; a refusal stays 8 s (the validation chip look). */
export const STATUS_NOTICE_MS = 3000;
export const REFUSAL_NOTICE_MS = 8000;

/** What `take_clipboard_notice` returns, parsed. */
export interface ClipboardNotice {
  kind: "status" | "hint" | "refusal";
  /** The line for the notice slot; empty when only the screen reader has something to say. */
  text: string;
  /** What the screen reader hears; empty for none. */
  announce: string;
}

/** The notice a copy, paste or duplicate left; `null` for none or a damaged string. */
export function parseClipboardNotice(json: string): ClipboardNotice | null {
  if (json === "") {
    return null;
  }
  try {
    const value = JSON.parse(json) as Partial<ClipboardNotice>;
    const kind = value.kind === "hint" || value.kind === "refusal" ? value.kind : "status";
    return { kind, text: value.text ?? "", announce: value.announce ?? "" };
  } catch {
    return null;
  }
}

/** The Layers tab's Duplicate tooltip names its key; the glyph is `CopyPlus` (`Copy` is the
 * clipboard's own, criterion 4 amended). */
export function duplicateTooltip(mac: boolean): string {
  return `Duplicate (${mac ? "Cmd" : "Ctrl"}+D)`;
}
