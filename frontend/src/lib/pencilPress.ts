// Which route a canvas press takes: the Pencil's samples or the tool's `pointer_down`
// (`specs/0158-pen-display` slice 6 criterion 11).

/** The session calls the press route needs. */
export interface PencilPressSession {
  handwriting_press_ends_edit(x: number, y: number): boolean;
  finish_text_edit(): boolean;
  pencil_feeds(): boolean;
}

/**
 * Whether the press at canvas-relative `(x, y)` goes to the Pencil. A press beside the text a
 * handwriting conversion put in edit mode ends the edit first, so the same press writes from its
 * first sample; touch never ends it.
 */
export function pressGoesToPencil(session: PencilPressSession, pointerType: string, x: number, y: number): boolean {
  if (pointerType !== "touch" && session.handwriting_press_ends_edit(x, y)) {
    session.finish_text_edit();
  }
  return session.pencil_feeds();
}
