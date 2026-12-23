// Turns the canvas's pointer events into the entry ring's drag calls (`specs/x0k2-continue-job` adrs X18,
// ux-notes 6, X46). No React and no DOM type, so the tests feed it plain objects.
import type { DragControl, Pt } from "./continueDrag.ts";

/** What the route reads of a pointer event. */
export interface PointerLike {
  button: number;
  isPrimary: boolean;
  pointerId: number;
  clientX: number;
  clientY: number;
  preventDefault: () => void;
  currentTarget: {
    getBoundingClientRect: () => { left: number; top: number };
    setPointerCapture?: (id: number) => void;
    releasePointerCapture?: (id: number) => void;
  };
}

/** The part of the editor session the route asks. */
export interface PointSession {
  screen_to_document: (x: number, y: number) => { x: number; y: number; free: () => void };
}

/** The route's four events and the pointer leaving. Each returns whether the drag took the event. */
export interface DragRoute {
  down: (event: PointerLike) => boolean;
  move: (event: PointerLike) => boolean;
  up: (event: PointerLike) => boolean;
  cancel: (event: PointerLike) => boolean;
  leave: () => void;
}

/** The route over `control`, asking `session` for document points; `onHot` is called when the pointer comes onto the ring. */
export function createDragRoute(control: DragControl, session: () => PointSession | null | undefined, onHot?: () => void): DragRoute {
  let held: number | null = null;
  let wasHot = false;
  const place = (event: PointerLike): { screen: Pt; at: Pt } | null => {
    const box = event.currentTarget.getBoundingClientRect();
    const screen: Pt = [event.clientX - box.left, event.clientY - box.top];
    const point = session()?.screen_to_document(screen[0], screen[1]);
    if (point === undefined) return null;
    const at: Pt = [point.x, point.y];
    point.free();
    return { screen, at };
  };
  const release = (event: PointerLike) => {
    try {
      event.currentTarget.releasePointerCapture?.(event.pointerId);
    } catch {
      // The pointer was already released.
    }
  };
  return {
    down(event) {
      if (event.button !== 0 || !event.isPrimary) return false;
      const where = place(event);
      if (where === null || !control.down(where.screen, where.at)) return false;
      held = event.pointerId;
      event.preventDefault();
      // The capture keeps the move and the release coming when the pointer leaves the canvas (ux-notes 6).
      event.currentTarget.setPointerCapture?.(event.pointerId);
      return true;
    },
    move(event) {
      const where = place(event);
      if (where === null) return false;
      if (held !== null) {
        // The held pointer drives the drag; another pointer is not the drag's.
        if (held !== event.pointerId) return false;
        control.move(where.at);
        return true;
      }
      control.hover(where.screen);
      // Over the ring the editor gets no move: its hover outline would show a second target (X46).
      const hot = control.view().hot;
      if (hot && !wasHot) onHot?.();
      wasHot = hot;
      return hot;
    },
    up(event) {
      if (held === null || held !== event.pointerId) return false;
      held = null;
      release(event);
      control.up();
      return true;
    },
    cancel(event) {
      if (held === null || held !== event.pointerId) return false;
      held = null;
      release(event);
      control.cancel();
      return true;
    },
    leave() {
      if (held !== null) return;
      wasHot = false;
      control.hover(null);
    },
  };
}
