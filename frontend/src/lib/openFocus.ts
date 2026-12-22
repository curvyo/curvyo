// Where the keyboard goes after a workspace opened from its cloud row (`specs/yccg-cloud`
// ux-notes 18.3 and 18.8; c1 UX pass 3, N8): a mouse press ends on the canvas, also when the
// Workspace section appears later and would focus its first row. Pure and free of imports so the
// node tests run it.

/** How long after a mouse press the tree does not take the focus by itself (ms). */
export const CANVAS_WISH_MS = 3000;

let canvasUntil = 0;

/** A mouse press opened a workspace at `now`: the canvas keeps the focus for a while. */
export function wantCanvasAfterOpen(now: number): void {
  canvasUntil = now + CANVAS_WISH_MS;
}

/** A key press opened it: the tree may take the focus. */
export function clearCanvasWish(): void {
  canvasUntil = 0;
}

/** Whether the tree may take the focus by itself at `now`. */
export function treeMayTakeFocus(now: number): boolean {
  return now >= canvasUntil;
}
