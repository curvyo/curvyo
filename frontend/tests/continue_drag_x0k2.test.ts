// `specs/x0k2-continue-job` slice 5 (criterion 23; adrs X18; ux-notes 6 "Drag", X44 to X47): the hit test,
// the snap, the drag's states and the canvas route, fed plain objects.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
  HIT_RADIUS_PX,
  type DragHost,
  type Placed,
  type Pt,
  SAME_XY_MM,
  createDragControl,
  dragIndex,
  entryToSay,
  beginDrag,
  hitsRing,
  isHandle,
  snapEntry,
} from "../src/lib/continueDrag.ts";
import { type PointerLike, createDragRoute } from "../src/lib/continueDragRoute.ts";

const placed: Placed = [
  [100, 100],
  [100, 100], // a second pass at the same XY (depth passes)
  [60, 100],
  null, // a point the page cannot place
  [20, 40],
];

test("X45: the ring is hit within 16 screen px and not beyond", () => {
  assert.equal(HIT_RADIUS_PX, 16);
  assert.equal(hitsRing([200, 100], [200, 100]), true);
  assert.equal(hitsRing([200, 100], [216, 100]), true);
  assert.equal(hitsRing([200, 100], [200, 116.1]), false);
  assert.equal(hitsRing([200, 100], [211, 111]), true, "11.3 px diagonal");
  assert.equal(hitsRing(null, [0, 0]), false);
});

test("criterion 23: the drag snaps to the nearest released point; at one XY the latest pass (lowest index)", () => {
  assert.equal(snapEntry(placed, [58, 99]), 2);
  assert.equal(snapEntry(placed, [18, 40]), 4);
  assert.equal(snapEntry(placed, [99, 100]), 0, "two passes at one XY: the latest, index 0");
  assert.equal(snapEntry([[5, 5], [5, 5 + SAME_XY_MM / 2], [5, 5]], [5, 5]), 0);
  assert.equal(snapEntry([[5, 5.5], [5, 5]], [5, 5]), 1, "beyond the tolerance the nearer one wins");
});

test("criterion 23: a strictly nearer point wins unless it lies within SAME_XY_MM of a lower one (X18)", () => {
  // 0.0495 from index 1, 0.0505 from index 0: the places differ by 0.1 mm, so they are two places.
  assert.equal(snapEntry([[0, 0], [0.1, 0]], [0.0505, 0]), 1);
  // Within the tolerance of each other they are one place and the latest pass (the lower index) is the entry.
  assert.equal(snapEntry([[0, 0], [SAME_XY_MM / 2, 0]], [SAME_XY_MM / 2, 0]), 0);
  assert.equal(snapEntry([[7, 7], [0, 0], [SAME_XY_MM / 2, 0]], [SAME_XY_MM, 0]), 1);
});

test("criterion 23: a point the page cannot place is no target, and nothing placed gives nothing", () => {
  assert.equal(snapEntry([null, null], [1, 1]), null);
  assert.equal(snapEntry([], [1, 1]), null);
  // Standing exactly where the unplaced point would be does not choose it.
  assert.notEqual(snapEntry(placed, [60, 70]), 3);
});

test("criterion 23: whatever the pointer does, the choice is one of the connector's points", () => {
  const drag = beginDrag(2, [60, 100], [60, 100]);
  for (let x = -50; x <= 250; x += 7) {
    for (let y = -50; y <= 250; y += 11) {
      const index = dragIndex(drag, placed, [x, y], 2);
      assert.ok(index >= 0 && index < placed.length && placed[index] !== null, `${x},${y} -> ${index}`);
    }
  }
  assert.equal(dragIndex(drag, [null], [0, 0], 2), 2, "nothing placed: the entry stays");
});

test("X44: the ring is a handle on a mill with two placed points on the machine's page, not waiting", () => {
  const base = { mill: true, onMachinePage: true, waiting: false, placed };
  assert.equal(isHandle(base), true);
  assert.equal(isHandle({ ...base, mill: false }), false, "a laser entry has one point");
  assert.equal(isHandle({ ...base, onMachinePage: false }), false);
  assert.equal(isHandle({ ...base, waiting: true }), false, "Earlier and Later are greyed too");
  assert.equal(isHandle({ ...base, placed: [[1, 1], null, null] }), false, "one placed point");
  assert.equal(isHandle({ ...base, placed: [[1, 1]] }), false, "a foreign file has one point: the line of today's rule");
});

function host(over: Partial<DragHost> = {}) {
  const state = { back: 0, sets: [] as number[] };
  const h: DragHost = {
    enabled: () => true,
    ringScreen: () => [300, 200] as Pt,
    placed: () => placed,
    back: () => state.back,
    setBack: (b) => {
      state.back = b;
      state.sets.push(b);
    },
    ...over,
  };
  return { h, state };
}

test("X44: a line being sent makes the ring no handle", () => {
  const base = { mill: true, onMachinePage: true, waiting: false, placed: [[1, 1], [2, 2]] as Placed };
  assert.equal(isHandle(base), true);
  assert.equal(isHandle({ ...base, sending: true }), false);
});

test("X46: a press on the ring starts the drag, a press elsewhere is not the drag's", () => {
  const control = createDragControl();
  const { h } = host();
  control.bind(h);
  assert.equal(control.down([400, 400], [0, 0]), false);
  assert.equal(control.view().dragging, false);
  assert.equal(control.down([310, 205], [100, 100]), true);
  assert.deepEqual(control.view(), { cursor: "grabbing", hot: true, dragging: true });
});

test("X44: a ring that is no handle is hot never and claims no press", () => {
  const control = createDragControl();
  const { h } = host({ enabled: () => false });
  control.bind(h);
  control.hover([300, 200]);
  assert.deepEqual(control.view(), { cursor: null, hot: false, dragging: false });
  assert.equal(control.down([300, 200], [100, 100]), false);
});

test("ux 6: hovering the ring shows grab and the accent, leaving it clears both", () => {
  const control = createDragControl();
  control.bind(host().h);
  let heard = 0;
  control.subscribe(() => heard++);
  control.hover([305, 200]);
  assert.deepEqual(control.view(), { cursor: "grab", hot: true, dragging: false });
  control.hover([306, 200]);
  assert.equal(heard, 1, "no news while it stays hot");
  control.hover([100, 100]);
  assert.deepEqual(control.view(), { cursor: null, hot: false, dragging: false });
});

test("criterion 23: the ring jumps from snap to snap and the entry follows; the drop keeps the last snap", () => {
  const control = createDragControl();
  const { h, state } = host();
  control.bind(h);
  assert.equal(control.down([300, 200], [100, 100]), true);
  assert.equal(control.move([80, 100]), true);
  assert.equal(control.move([61, 99]), true);
  assert.equal(state.back, 2);
  assert.equal(control.move([21, 41]), true);
  assert.equal(state.back, 4);
  assert.deepEqual(state.sets, [2, 4], "only a change moves the entry");
  assert.equal(control.up(), true);
  assert.equal(state.back, 4, "dropped where the last snap put it");
  assert.equal(control.view().dragging, false);
});

test("X18: the press's offset from the ring's centre does not make the ring jump", () => {
  const control = createDragControl();
  const { h, state } = host();
  state.back = 2; // the ring stands at [60, 100]
  control.bind(h);
  // Pressed 12 mm right of the ring's centre; not moving keeps the entry.
  assert.equal(control.down([300, 200], [72, 100]), true);
  control.move([72, 100]);
  control.move([73, 101]);
  assert.equal(state.back, 2);
  assert.deepEqual(state.sets, []);
});

test("criterion 23: Escape and a cancel restore the entry the drag began with, once", () => {
  const control = createDragControl();
  const { h, state } = host();
  state.back = 1;
  control.bind(h);
  control.down([300, 200], [100, 100]);
  control.move([20, 40]);
  assert.equal(state.back, 4);
  assert.equal(control.cancel(), true);
  assert.equal(state.back, 1);
  assert.equal(control.cancel(), false, "the second Escape is the bar's");
  assert.equal(control.up(), false);
  assert.equal(control.move([20, 40]), false, "the pointer is not held any more");
});

test("X46: unbinding in a drag ends it without touching the entry", () => {
  const control = createDragControl();
  const { h, state } = host();
  const unbind = control.bind(h);
  control.down([300, 200], [100, 100]);
  unbind();
  assert.equal(control.view().dragging, false);
  assert.equal(control.cancel(), false);
  assert.deepEqual(state.sets, []);
});

// The canvas path: plain events through the route, as `Canvas.tsx` forwards them.
function pointer(over: Partial<PointerLike> & { x: number; y: number }) {
  const log = { prevented: 0, captured: [] as number[], released: [] as number[] };
  const event: PointerLike = {
    button: 0,
    isPrimary: true,
    pointerId: 7,
    clientX: over.x + 10,
    clientY: over.y + 20,
    preventDefault: () => log.prevented++,
    currentTarget: {
      getBoundingClientRect: () => ({ left: 10, top: 20 }),
      setPointerCapture: (id) => log.captured.push(id),
      releasePointerCapture: (id) => log.released.push(id),
    },
    ...over,
  };
  return { event, log };
}

// 1 screen px is 0.5 document mm, with the origin at the canvas corner.
const session = () => ({ screen_to_document: (x: number, y: number) => ({ x: x * 0.5, y: y * 0.5, free() {} }) });

test("X46: the route claims a press on the ring, captures the pointer and carries the drag to the drop", () => {
  const control = createDragControl();
  const { h, state } = host({ ringScreen: () => [200, 200] });
  control.bind(h);
  const route = createDragRoute(control, session);
  const away = pointer({ x: 50, y: 50 });
  assert.equal(route.down(away.event), false);
  assert.equal(away.log.prevented, 0, "every other press is the editor's");
  const press = pointer({ x: 205, y: 200 });
  assert.equal(route.down(press.event), true);
  assert.equal(press.log.prevented, 1);
  assert.deepEqual(press.log.captured, [7]);
  const move = pointer({ x: 120, y: 200 }); // document (60, 100)
  assert.equal(route.move(move.event), true);
  assert.equal(state.back, 2);
  const up = pointer({ x: 500, y: 600 }); // released far outside: drops at the last snap
  assert.equal(route.up(up.event), true);
  assert.deepEqual(up.log.released, [7]);
  assert.equal(state.back, 2);
  assert.equal(route.up(up.event), false);
});

test("ux 6: a pointer cancel restores the entry; a right press and a second pointer are not the drag's", () => {
  const control = createDragControl();
  const { h, state } = host({ ringScreen: () => [200, 200] });
  control.bind(h);
  const route = createDragRoute(control, session);
  assert.equal(route.down(pointer({ x: 200, y: 200, button: 2 }).event), false);
  assert.equal(route.down(pointer({ x: 200, y: 200, isPrimary: false }).event), false);
  assert.equal(route.down(pointer({ x: 200, y: 200 }).event), true);
  route.move(pointer({ x: 40, y: 80 }).event);
  assert.equal(state.back, 4);
  assert.equal(route.move(pointer({ x: 100, y: 100, pointerId: 9 }).event), false, "another pointer");
  assert.equal(route.cancel(pointer({ x: 0, y: 0 }).event), true);
  assert.equal(state.back, 0);
});

test("ux 6: a move without a press makes the ring hot over it, leaving the canvas cools it", () => {
  const control = createDragControl();
  control.bind(host({ ringScreen: () => [200, 200] }).h);
  const route = createDragRoute(control, session);
  assert.equal(route.move(pointer({ x: 50, y: 50 }).event), false, "away from the ring the editor sees the move");
  assert.equal(route.move(pointer({ x: 205, y: 205 }).event), true, "over the ring the editor gets none: no hover outline");
  assert.equal(control.view().cursor, "grab");
  route.leave();
  assert.equal(control.view().cursor, null);
});

test("ux 6: the editor is told once when the pointer comes onto the ring, to drop its own hover", () => {
  const control = createDragControl();
  control.bind(host({ ringScreen: () => [200, 200] }).h);
  let told = 0;
  const route = createDragRoute(control, session, () => (told += 1));
  route.move(pointer({ x: 50, y: 50 }).event);
  route.move(pointer({ x: 205, y: 205 }).event);
  route.move(pointer({ x: 206, y: 206 }).event);
  assert.equal(told, 1);
  route.move(pointer({ x: 50, y: 50 }).event);
  route.move(pointer({ x: 205, y: 205 }).event);
  assert.equal(told, 2, "again after the pointer left the ring");
});

test("ux 12: the entry is said once at a drop that moved it, and not when Escape or a cancel put it back", () => {
  const start = { dragFrom: null, lastBack: 0 };
  // Pressing and snapping say nothing; the drop says once.
  let step = entryToSay({ ...start, dragging: true, back: 0, said: true });
  assert.equal(step.say, false);
  step = entryToSay({ ...step, dragging: true, back: 2, said: true });
  assert.equal(step.say, false, "a snap is not said");
  step = entryToSay({ ...step, dragging: false, back: 2, said: true });
  assert.equal(step.say, true, "the drop is");
  // Escape: back returns to where the drag began in the render that ends it.
  step = entryToSay({ dragFrom: 1, lastBack: 3, dragging: false, back: 1, said: true });
  assert.equal(step.say, false, "restored, so nothing changed");
  // A press without a move, and an Earlier press outside a drag.
  step = entryToSay({ ...start, dragging: true, back: 0, said: false });
  assert.equal(entryToSay({ ...step, dragging: false, back: 0, said: false }).say, false);
  assert.equal(entryToSay({ dragFrom: null, lastBack: 0, dragging: false, back: 1, said: true }).say, true);
  assert.equal(entryToSay({ dragFrom: null, lastBack: 0, dragging: false, back: 1, said: false }).say, false, "before any press of the bar");
});

test("criterion 23, X46: Canvas only forwards, the bar answers Escape with the drag first, and the ring is its own", () => {
  const read = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");
  const canvas = read("components/Canvas.tsx");
  assert.match(canvas, /dragRoute\.down\(/);
  assert.match(canvas, /dragRoute\.move\(/);
  assert.match(canvas, /dragRoute\.up\(/);
  assert.match(canvas, /dragRoute\.cancel\(/);
  assert.match(canvas, /grabbing|dragView\.cursor/);
  const bar = read("components/ContinueBar.tsx");
  const keys = read("hooks/useContinueEscape.ts");
  const escape = keys.indexOf("continueDrag.cancel()");
  assert.ok(escape > 0 && escape < keys.indexOf("close(true);\n    };"), "the first Escape ends the drag only");
  assert.match(read("hooks/useContinueDrag.ts"), /\[handle, ringScreen, key\]/, "a list change ends a drag under way");
  assert.match(canvas, /onLostPointerCapture/);
  assert.match(bar, /showEntry\(at\[0\], at\[1\], drag\.hot\)/, "the entry ring is its own, not the Focus point's ring");
  assert.doesNotMatch(bar, /clearRing|\bring\(/);
});
