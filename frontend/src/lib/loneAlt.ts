// Which lone Alt press the page keeps from the browser (`specs/0175-editing-basics` criterion 26):
// a lone Alt press or release would focus the menu bar in some browsers and on Windows. Pure, so
// it is tested without a window.

/** The tools that use Alt on the canvas: the Select tool's gestures, snapping inversion of the
 * drawing tools, and the Node tool's lasso. */
export const LONE_ALT_TOOLS: readonly string[] = [
  "select",
  "node",
  "pen",
  "rectangle",
  "ellipse",
  "polygon-star",
  "measure",
];

/** What the handler needs of a `keydown` or `keyup`. */
export interface AltKeyEvent {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altGraph: boolean;
}

/** Whether the Alt event is `preventDefault`ed: the Alt key itself (text-entry chords stay
 * native, AltGr stays native), with the pointer on the canvas and a tool from the list. In the
 * Sketch workbench a form control keeps its Alt. */
export function preventsLoneAlt(
  event: AltKeyEvent,
  context: { pointerOnCanvas: boolean; tool: string; sketchFormControl: boolean },
): boolean {
  return (
    event.key === "Alt" &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.altGraph &&
    !context.sketchFormControl &&
    context.pointerOnCanvas &&
    LONE_ALT_TOOLS.includes(context.tool)
  );
}
