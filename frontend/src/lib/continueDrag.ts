// The entry ring's drag as pure logic (`specs/x0k2-continue-job` adrs X18, ux-notes 6 "Drag", X44 to X47),
// so the tests load it without a bundler. The entry stays the flow's `back` index that Earlier and
// Later move; a drag only chooses that index.

/** The design system's "Handle hit-test radius": screen-space, at any zoom (X45). */
export const HIT_RADIUS_PX = 16;

/** Entry points whose places lie within this distance (mm) are one place: the latest pass wins (X18). */
export const SAME_XY_MM = 0.01;

/** A point in document mm. */
export type Pt = readonly [number, number];

/** The page's place for each entry point of the row, in the row's order; `null` where the page cannot place it. */
export type Placed = readonly (Pt | null)[];

/** Whether a press at `pointer` (screen CSS px) hits the ring drawn at `ring` (screen CSS px). */
export function hitsRing(ring: Pt | null, pointer: Pt): boolean {
  // oxlint-disable-next-line no-restricted-properties -- a pointer distance against a pixel threshold, nothing is stored
  return ring !== null && Math.hypot(pointer[0] - ring[0], pointer[1] - ring[1]) <= HIT_RADIUS_PX;
}

/**
 * The entry point nearest to `at` among the placed ones; of points within `SAME_XY_MM` of the nearest
 * the lowest index, which is the latest pass (the list is newest first, adrs X2). A point the page
 * cannot place is no target. `null` when nothing is placed.
 */
export function snapEntry(placed: Placed, at: Pt): number | null {
  let nearest: number | null = null;
  let nearestDistance = Infinity;
  placed.forEach((point, index) => {
    if (point === null) return;
    // oxlint-disable-next-line no-restricted-properties -- a pointer distance against a pixel threshold, nothing is stored
    const distance = Math.hypot(point[0] - at[0], point[1] - at[1]);
    if (distance < nearestDistance) {
      nearest = index;
      nearestDistance = distance;
    }
  });
  const best = nearest === null ? null : placed[nearest];
  if (best === null) return null;
  // The same place is one place (X18): the lowest index there, which is the latest pass.
  // oxlint-disable-next-line no-restricted-properties -- a pointer distance against a pixel threshold, nothing is stored
  return placed.findIndex((point) => point !== null && Math.hypot(point[0] - best[0], point[1] - best[1]) <= SAME_XY_MM);
}

/** What decides whether the ring is a handle (X44): the footer machine's page, a mill, an entry that is
 * not waiting at a tool change and at least two entry points the page places. */
export interface Handle {
  mill: boolean;
  onMachinePage: boolean;
  waiting: boolean;
  /** The line is on its way to the machine: the entry is not the owner's to move now. */
  sending?: boolean;
  placed: Placed;
}

/** Whether the entry ring is a handle: a laser entry, one placed point or a waiting entry is not. */
export function isHandle(handle: Handle): boolean {
  return handle.mill && handle.onMachinePage && !handle.waiting && handle.sending !== true && handle.placed.filter((p) => p !== null).length >= 2;
}

/** The bar's announcement state across renders and what to say after one. */
export interface Speech {
  /** The entry the drag began with, `null` outside a drag. */
  dragFrom: number | null;
  /** The entry of the render before. */
  lastBack: number;
  dragging: boolean;
  back: number;
  /** Earlier or Later was pressed in this bar. */
  said: boolean;
}

/** Said once per change by Earlier or Later, and once at a drop that moved the entry; never at a snap and
 * never when Escape or a cancel put the entry back (ux-notes 12, X46). Returns the next state. */
export function entryToSay(now: Speech): Speech & { say: boolean } {
  if (now.dragging) return { ...now, dragFrom: now.dragFrom ?? now.lastBack, lastBack: now.back, say: false };
  if (now.dragFrom !== null) return { ...now, dragFrom: null, lastBack: now.back, say: now.back !== now.dragFrom };
  return { ...now, lastBack: now.back, say: now.said && now.lastBack !== now.back };
}

/** A drag that is under way: where it began and how far the pointer was from the ring's centre. */
export interface Drag {
  /** The index the entry had when the drag began: what Escape restores. */
  start: number;
  /** The ring's centre minus the pointer at the press, so the ring does not jump (document mm). */
  grab: Pt;
}

/** The drag that a press begins: `ring` is the ring's place and `at` the pointer's, document mm. */
export function beginDrag(start: number, ring: Pt, at: Pt): Drag {
  return { start, grab: [ring[0] - at[0], ring[1] - at[1]] };
}

/** The index a pointer at `at` chooses: the nearest released point to where the ring would stand;
 * `current` where nothing is placed. */
export function dragIndex(drag: Drag, placed: Placed, at: Pt, current: number): number {
  return snapEntry(placed, [at[0] + drag.grab[0], at[1] + drag.grab[1]]) ?? current;
}

/** The cursor over the canvas for the handle: `grabbing` while held, `grab` over it, else none. */
export type HandleCursor = "grab" | "grabbing" | null;

/** What the canvas and the bar read of the drag. */
export interface DragView {
  cursor: HandleCursor;
  /** The ring is under the pointer or held: it shows in the accent. */
  hot: boolean;
  dragging: boolean;
}

/** What the bar tells the drag: where the ring is and how to move the entry. */
export interface DragHost {
  /** Whether the ring is a handle now (`isHandle`). */
  enabled: () => boolean;
  /** The ring's centre in screen CSS px, `null` while it is not drawn. */
  ringScreen: () => Pt | null;
  /** The places of the entry points, document mm. */
  placed: () => Placed;
  /** The index of the entry now. */
  back: () => number;
  setBack: (back: number) => void;
}

/** The drag's controller: one per app, bound by the open bar, read by the canvas. */
export interface DragControl {
  bind: (host: DragHost) => () => void;
  /** The pointer moved without a press: whether the ring is hot. */
  hover: (screen: Pt | null) => void;
  /** A primary press: whether the drag claimed it (then the editor gets nothing). */
  down: (screen: Pt, at: Pt) => boolean;
  /** The pointer moved with the press held: whether the drag took it. */
  move: (at: Pt) => boolean;
  /** The press ended: whether a drag ended (it drops at the last snap). */
  up: () => boolean;
  /** Escape or a pointer cancel: the entry returns to where the drag began; whether a drag was under way. */
  cancel: () => boolean;
  view: () => DragView;
  subscribe: (listener: () => void) => () => void;
}

const IDLE: DragView = { cursor: null, hot: false, dragging: false };

/** A drag controller with no host bound. */
export function createDragControl(): DragControl {
  let host: DragHost | null = null;
  let drag: Drag | null = null;
  let hovered = false;
  let snapshot: DragView = IDLE;
  const listeners = new Set<() => void>();
  const publish = () => {
    const next: DragView =
      host === null || !host.enabled()
        ? IDLE
        : drag !== null
          ? { cursor: "grabbing", hot: true, dragging: true }
          : hovered
            ? { cursor: "grab", hot: true, dragging: false }
            : IDLE;
    if (next.cursor === snapshot.cursor && next.hot === snapshot.hot && next.dragging === snapshot.dragging) return;
    snapshot = next;
    for (const listener of listeners) listener();
  };
  return {
    bind(next) {
      host = next;
      publish();
      return () => {
        if (host !== next) return;
        host = null;
        drag = null;
        hovered = false;
        publish();
      };
    },
    hover(screen) {
      const over = host !== null && host.enabled() && screen !== null && hitsRing(host.ringScreen(), screen);
      if (over === hovered) return;
      hovered = over;
      publish();
    },
    down(screen, at) {
      if (host === null || !host.enabled() || !hitsRing(host.ringScreen(), screen)) return false;
      const back = host.back();
      const place = host.placed()[back];
      // A ring that stands on no placed point (the entry is one the page cannot place) has nothing to hold.
      drag = beginDrag(back, place ?? at, at);
      hovered = true;
      publish();
      return true;
    },
    move(at) {
      if (host === null || drag === null) return false;
      const now = host.back();
      const next = dragIndex(drag, host.placed(), at, now);
      if (next !== now) host.setBack(next);
      return true;
    },
    up() {
      if (drag === null) return false;
      drag = null;
      publish();
      return true;
    },
    cancel() {
      if (host === null || drag === null) return false;
      host.setBack(drag.start);
      drag = null;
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

/** The app's one drag. */
export const continueDrag = createDragControl();
