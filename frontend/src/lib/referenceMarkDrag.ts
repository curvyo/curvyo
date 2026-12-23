// The drag of a job's reference mark on the canvas as pure logic (`specs/x0k2-continue-job` criterion 36, ux-notes
// 18.4, X42), so the tests load it without a bundler. The session decides what a press grabs (`at`: the Select
// tool, within 8 px of a cross, no object there); a drag only follows the pointer and one drop writes one step.
import type { PointerLike } from "./continueDragRoute.ts";

/** A point in canvas CSS px. */
export type Px = readonly [number, number];

/** What the control asks of the session. */
export interface MarkHost {
  /** The mark (0 or 1) a press at `screen` grabs, -1 for none. */
  at: (screen: Px) => number;
  /** Drops mark `index` where the pointer stands: one undo step. */
  drop: (index: number, screen: Px) => void;
}

/** What the canvas and the overlay read of the drag. */
export interface MarkView {
  /** The mark under the pointer or held, else `null`: it shows in the accent. */
  hot: number | null;
  /** The mark held and where the pointer is, else `null`: the overlay draws it there. */
  held: { index: number; at: Px } | null;
}

const IDLE: MarkView = { hot: null, held: null };

/** The drag's controller: one per app, read by the canvas and the overlay. */
export interface MarkDrag {
  bind: (host: MarkHost | null) => void;
  hover: (screen: Px | null) => void;
  down: (screen: Px) => boolean;
  move: (screen: Px) => boolean;
  up: () => boolean;
  /** Escape or a pointer cancel: the mark stays where it was; whether a drag was under way. */
  cancel: () => boolean;
  view: () => MarkView;
  subscribe: (listener: () => void) => () => void;
}

/** A drag controller with no host bound. */
export function createMarkDrag(): MarkDrag {
  let host: MarkHost | null = null;
  let hot: number | null = null;
  let held: { index: number; at: Px } | null = null;
  let snapshot: MarkView = IDLE;
  const listeners = new Set<() => void>();
  const publish = () => {
    const next: MarkView = held !== null ? { hot: held.index, held } : hot !== null ? { hot, held: null } : IDLE;
    if (next.hot === snapshot.hot && next.held?.index === snapshot.held?.index && next.held?.at[0] === snapshot.held?.at[0] && next.held?.at[1] === snapshot.held?.at[1]) return;
    snapshot = next;
    for (const listener of listeners) listener();
  };
  return {
    bind(next) {
      host = next;
      hot = null;
      held = null;
      publish();
    },
    hover(screen) {
      if (held !== null) return;
      const index = host === null || screen === null ? -1 : host.at(screen);
      const next = index >= 0 ? index : null;
      if (next === hot) return;
      hot = next;
      publish();
    },
    down(screen) {
      const index = host === null ? -1 : host.at(screen);
      if (index < 0) return false;
      held = { index, at: screen };
      publish();
      return true;
    },
    move(screen) {
      if (held === null) return false;
      held = { index: held.index, at: screen };
      publish();
      return true;
    },
    up() {
      if (held === null) return false;
      const done = held;
      held = null;
      host?.drop(done.index, done.at);
      publish();
      return true;
    },
    cancel() {
      if (held === null) return false;
      held = null;
      publish();
      return true;
    },
    view: () => snapshot,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

/** The app's one mark drag. */
export const markDrag = createMarkDrag();

/** The route's events: each returns whether the drag took it. */
export interface MarkRoute {
  down: (event: PointerLike) => boolean;
  move: (event: PointerLike) => boolean;
  up: (event: PointerLike) => boolean;
  cancel: (event: PointerLike) => boolean;
  leave: () => void;
}

/** Turns the canvas's pointer events into the drag's calls; the held pointer is captured so the drop comes from anywhere. */
export function createMarkRoute(control: MarkDrag): MarkRoute {
  let pointer: number | null = null;
  const place = (event: PointerLike): Px => {
    const box = event.currentTarget.getBoundingClientRect();
    return [event.clientX - box.left, event.clientY - box.top];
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
      if (event.button !== 0 || !event.isPrimary || !control.down(place(event))) return false;
      pointer = event.pointerId;
      event.preventDefault();
      event.currentTarget.setPointerCapture?.(event.pointerId);
      return true;
    },
    move(event) {
      if (pointer !== null) return pointer === event.pointerId && control.move(place(event));
      control.hover(place(event));
      // Over a cross the editor gets no move: its hover outline would show a second target.
      return control.view().hot !== null;
    },
    up(event) {
      if (pointer === null || pointer !== event.pointerId) return false;
      pointer = null;
      release(event);
      return control.up();
    },
    cancel(event) {
      if (pointer === null || pointer !== event.pointerId) return false;
      pointer = null;
      release(event);
      return control.cancel();
    },
    leave() {
      if (pointer === null) control.hover(null);
    },
  };
}
