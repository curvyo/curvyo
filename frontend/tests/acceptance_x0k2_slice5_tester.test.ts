// Tester acceptance tests of `specs/x0k2-continue-job/specification.md` criteria 23 and 24 (slice 5:
// the drag of the entry ring), written from the specification and `ux-notes.md` sections 5, 6 (Drag,
// amended 2026-12-22), 10 and 12 and `adrs.md` X18, X44 to X47, before the implementation was read.
// Only the exported names the plan and the ADR name are used: HIT_RADIUS_PX, hitsRing, snapEntry,
// isHandle, createDragControl (down, move, up, cancel, hover, view, bind) and createDragRoute.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  HIT_RADIUS_PX,
  createDragControl,
  hitsRing,
  isHandle,
  snapEntry,
  type DragHost,
  type Handle,
  type Pt,
} from "../src/lib/continueDrag.ts";
import { createDragRoute, type PointerLike, type PointSession } from "../src/lib/continueDragRoute.ts";

// Placed entry points in document mm, index 0 is the proposal, later indexes are earlier passes
// (the list is newest first, ADR X2). Null: the page cannot place that point (ADR X18).
const LINE: (Pt | null)[] = [
  [100, 100],
  [80, 100],
  [60, 100],
];

type Fixture = {
  host: DragHost;
  state: { back: number; sets: number[]; enabled: boolean; ring: Pt | null; placed: (Pt | null)[] };
};

function fixture(over: Partial<Fixture["state"]> = {}): Fixture {
  const state = { back: 0, sets: [] as number[], enabled: true, ring: [100, 100] as Pt | null, placed: LINE, ...over };
  const host: DragHost = {
    enabled: () => state.enabled,
    ringScreen: () => state.ring,
    placed: () => state.placed,
    back: () => state.back,
    setBack: (b: number) => {
      state.back = b;
      state.sets.push(b);
    },
  };
  return { host, state };
}

// ---- Criterion 23: the hit area is 16 px around the ring (ux-notes 6, X45) -----------------------

test("criterion 23: the hit radius is the design system's 16 px", () => {
  assert.equal(HIT_RADIUS_PX, 16);
});

test("criterion 23: a press 15 px from the ring's centre hits it, one 17 px away does not", () => {
  assert.equal(hitsRing([100, 100], [115, 100]), true, "15 px hits");
  assert.equal(hitsRing([100, 100], [117, 100]), false, "17 px misses");
  assert.equal(hitsRing([100, 100], [100, 115]), true, "15 px hits vertically");
  assert.equal(hitsRing([100, 100], [100, 117]), false, "17 px misses vertically");
});

test("criterion 23: the hit test is diagonal-safe (12 px on each axis is about 17 px and misses)", () => {
  assert.equal(hitsRing([100, 100], [109, 109]), true, "about 12.7 px hits");
  assert.equal(hitsRing([100, 100], [112, 112]), false, "about 17 px misses");
});

test("criterion 23: no ring drawn means no hit", () => {
  assert.equal(hitsRing(null, [100, 100]), false);
});

// ---- Criterion 23: snapping to the nearest released point, at or before the proposal -------------

test("criterion 23: the drag snaps to the nearest released entry point", () => {
  assert.equal(snapEntry(LINE, [78, 100]), 1, "closest to the second pass");
  assert.equal(snapEntry(LINE, [55, 100]), 2, "closest to the third pass");
  assert.equal(snapEntry(LINE, [99, 100]), 0, "closest to the proposal");
});

test("criterion 23: the snap result is always an index of entry_points, never a position", () => {
  for (const x of [-500, -20, 0, 30, 61, 79, 90, 100, 150, 900]) {
    const i = snapEntry(LINE, [x, 100]);
    assert.ok(Number.isInteger(i), `integer for x=${x}`);
    assert.ok(i !== null && i >= 0 && i < LINE.length, `in range for x=${x}`);
  }
});

test("criterion 23: several passes at one XY snap to the latest one (the lowest index)", () => {
  const depth: (Pt | null)[] = [
    [100, 100],
    [80, 100],
    [80, 100],
  ];
  assert.equal(snapEntry(depth, [80, 100]), 1, "the latest of the two passes at 80");
});

test("criterion 23: points within 0.01 mm of each other count as one XY", () => {
  const near: (Pt | null)[] = [
    [100, 100],
    [100.005, 100],
  ];
  assert.equal(snapEntry(near, [100.005, 100]), 0, "the latest, index 0, wins");
});

test("criterion 23: a point the page cannot place (null) is never a snap target", () => {
  const gap: (Pt | null)[] = [
    [100, 100],
    null,
    [60, 100],
  ];
  assert.equal(snapEntry(gap, [75, 100]), 2, "the null in the middle is skipped: 60 is nearer than 100");
  assert.equal(snapEntry(gap, [99, 100]), 0);
});

test("criterion 23: no placed point at all means no snap target", () => {
  assert.equal(snapEntry([], [0, 0]), null);
  assert.equal(snapEntry([null, null], [0, 0]), null);
});

// ---- Criterion 23: when the handle is a handle (ux-notes 6, X44) -------------------------------

const mill = (over: Partial<Handle> = {}): Handle => ({
  mill: true,
  onMachinePage: true,
  waiting: false,
  placed: LINE,
  ...over,
});

test("criterion 23: a mill entry with two or more placed points is a handle", () => {
  assert.equal(isHandle(mill()), true);
  assert.equal(isHandle(mill({ placed: [[1, 1], [2, 2]] })), true);
});

test("criterion 23: a laser entry is never a handle (one point, X44)", () => {
  assert.equal(isHandle(mill({ mill: false })), false);
  assert.equal(isHandle(mill({ mill: false, placed: [[1, 1], [2, 2]] })), false);
});

test("criterion 23: a mill entry with one placed point is not a handle (X44)", () => {
  assert.equal(isHandle(mill({ placed: [[1, 1]] })), false);
  assert.equal(isHandle(mill({ placed: [[1, 1], null] })), false, "one placed point, one null");
});

test("criterion 23: an entry on another page or waiting at a tool change is not a handle", () => {
  assert.equal(isHandle(mill({ onMachinePage: false })), false);
  assert.equal(isHandle(mill({ waiting: true })), false);
});

test("criterion 23: a mill two-point reference step leaves the entry a handle (X47)", () => {
  // The reference step is not a field of Handle: the drag stays available while it is open.
  assert.equal(isHandle(mill({ placed: [[100, 100], [60, 100]] })), true);
});

// ---- Criterion 23: the drag, its ends and its cancel (ux-notes 6, X46) --------------------------

test("criterion 23: a press within 16 px of the ring starts the drag and the editor gets nothing", () => {
  const { host } = fixture();
  const c = createDragControl();
  c.bind(host);
  assert.equal(c.down([108, 100], [108, 100]), true, "the drag claims the press");
  assert.equal(c.view().dragging, true);
});

test("criterion 23: a press outside 16 px is left to the editor (the Select tool)", () => {
  const { host } = fixture();
  const c = createDragControl();
  c.bind(host);
  assert.equal(c.down([130, 100], [130, 100]), false);
  assert.equal(c.view().dragging, false);
});

test("criterion 23: a laser entry (not a handle) is never dragged", () => {
  const { host } = fixture({ enabled: false });
  const c = createDragControl();
  c.bind(host);
  assert.equal(c.down([100, 100], [100, 100]), false);
  c.hover([100, 100]);
  assert.equal(c.view().cursor, null, "no grab cursor on a laser entry");
  assert.equal(c.view().hot, false, "no accent on a laser entry");
});

test("criterion 23: no drag without a bound bar", () => {
  const c = createDragControl();
  assert.equal(c.down([100, 100], [100, 100]), false);
});

test("criterion 23: after the bar unbinds, the ring is no longer a handle", () => {
  const { host } = fixture();
  const c = createDragControl();
  const unbind = c.bind(host);
  unbind();
  assert.equal(c.down([100, 100], [100, 100]), false);
});

test("criterion 23: the drag moves the entry to the nearest snap as the pointer moves", () => {
  const { host, state } = fixture();
  const c = createDragControl();
  c.bind(host);
  c.down([100, 100], [100, 100]);
  c.move([79, 100]);
  assert.equal(state.back, 1, "snapped to the second pass");
  c.move([56, 100]);
  assert.equal(state.back, 2, "snapped to the third pass");
  c.move([100, 100]);
  assert.equal(state.back, 0, "back to the proposal");
  assert.equal(c.up(), true, "a drag ended");
});

test("criterion 23: the ring never sits between two points during a drag", () => {
  const { host, state } = fixture();
  const c = createDragControl();
  c.bind(host);
  c.down([100, 100], [100, 100]);
  for (const x of [95, 88, 84, 70, 65, 40, 10]) {
    c.move([x, 100]);
    assert.ok(Number.isInteger(state.back) && state.back >= 0 && state.back < LINE.length, `index at x=${x}`);
  }
  c.up();
});

test("criterion 23: Escape during the drag restores the entry where the drag began", () => {
  // The ring stands where entry 1 is (the host state must agree with `back`).
  const { host, state } = fixture({ back: 1, ring: [80, 100] });
  const c = createDragControl();
  c.bind(host);
  c.down([80, 100], [80, 100]);
  c.move([56, 100]);
  assert.equal(state.back, 2, "the drag moved the entry");
  assert.equal(c.cancel(), true, "Escape ended the drag");
  assert.equal(state.back, 1, "restored to the start index 1");
  assert.equal(c.view().dragging, false);
});

test("criterion 23: a pointer cancel restores the entry the same as Escape (X46)", () => {
  const { host, state } = fixture();
  const c = createDragControl();
  c.bind(host);
  c.down([100, 100], [100, 100]);
  c.move([60, 100]);
  c.cancel();
  assert.equal(state.back, 0);
});

test("criterion 23: the first Escape ends only the drag; a second Escape finds no drag (the mode ends elsewhere)", () => {
  const { host } = fixture();
  const c = createDragControl();
  c.bind(host);
  c.down([100, 100], [100, 100]);
  assert.equal(c.cancel(), true);
  assert.equal(c.cancel(), false, "no drag under way: the bar's own Escape takes it");
});

test("criterion 23: a drop keeps the entry at the last snap", () => {
  const { host, state } = fixture();
  const c = createDragControl();
  c.bind(host);
  c.down([100, 100], [100, 100]);
  c.move([62, 100]);
  c.up();
  assert.equal(state.back, 2);
});

test("criterion 23: a press beside the ring's centre with no move leaves the entry unchanged", () => {
  const { host, state } = fixture({ back: 1 });
  const c = createDragControl();
  c.bind(host);
  c.down([104, 100], [104, 100]);
  c.up();
  assert.equal(state.back, 1, "the ring did not jump to a point");
});

test("criterion 23: a drag over a same-XY pair takes the latest pass", () => {
  const depth: (Pt | null)[] = [
    [100, 100],
    [80, 100],
    [80, 100],
  ];
  const { host, state } = fixture({ placed: depth, back: 0 });
  const c = createDragControl();
  c.bind(host);
  c.down([100, 100], [100, 100]);
  c.move([80, 100]);
  assert.equal(state.back, 1, "index 1 is the latest of the pair");
  c.up();
});

test("criterion 23: a pointer far from every point still leaves an index in range (no floating ring)", () => {
  const { host, state } = fixture();
  const c = createDragControl();
  c.bind(host);
  c.down([100, 100], [100, 100]);
  c.move([100, 900]);
  assert.ok(state.back >= 0 && state.back < LINE.length);
  c.up();
});

test("criterion 23: the hover accent and the grab and grabbing cursors follow the handle rule", () => {
  const { host } = fixture();
  const c = createDragControl();
  c.bind(host);
  c.hover([108, 100]);
  assert.equal(c.view().cursor, "grab");
  assert.equal(c.view().hot, true);
  c.down([108, 100], [108, 100]);
  assert.equal(c.view().cursor, "grabbing");
  c.up();
  c.hover([300, 300]);
  assert.equal(c.view().cursor, null);
  assert.equal(c.view().hot, false);
});

test("criterion 23: the drag takes effect in the editor's own press path only when it claims the press", () => {
  const { host } = fixture();
  const c = createDragControl();
  c.bind(host);
  assert.equal(c.move([100, 100]), false, "a move without a press is not the drag's");
  assert.equal(c.up(), false, "a release without a drag is not the drag's");
});

// ---- Criterion 23: the canvas route (pointer events as plain objects, ux-notes 6) ---------------

const rect = { left: 10, top: 20 };
const ev = (clientX: number, clientY: number, over: Partial<PointerLike> = {}): PointerLike =>
  ({
    button: 0,
    isPrimary: true,
    pointerId: 1,
    clientX,
    clientY,
    preventDefault: () => {},
    currentTarget: { getBoundingClientRect: () => rect },
    ...over,
  }) as PointerLike;

const session = (): PointSession => ({
  screen_to_document: (x: number, y: number) => ({ x, y, free: () => {} }),
});

test("criterion 23: the route claims a primary press on the ring and ignores a secondary button", () => {
  const { host } = fixture();
  const c = createDragControl();
  c.bind(host);
  const r = createDragRoute(c, session);
  assert.equal(r.down(ev(10 + 108, 20 + 100, { button: 2 })), false, "right button is not the drag's");
  assert.equal(r.down(ev(10 + 108, 20 + 100)), true);
});

test("criterion 23: the route keeps the drag through a leave and drops at the last snap (X46)", () => {
  const { host, state } = fixture();
  const c = createDragControl();
  c.bind(host);
  const r = createDragRoute(c, session);
  r.down(ev(10 + 100, 20 + 100));
  r.move(ev(10 + 62, 20 + 100));
  r.leave();
  assert.equal(r.up(ev(10 + 62, 20 + 100)), true, "the release is still the drag's");
  assert.equal(state.back, 2, "dropped at the last snap, not restored");
});

test("criterion 23: the route's cancel restores the entry", () => {
  const { host, state } = fixture();
  const c = createDragControl();
  c.bind(host);
  const r = createDragRoute(c, session);
  r.down(ev(10 + 100, 20 + 100));
  r.move(ev(10 + 62, 20 + 100));
  assert.equal(r.cancel(ev(10 + 62, 20 + 100)), true);
  assert.equal(state.back, 0);
});

test("criterion 23: a move without a held press is not the drag's", () => {
  const { host } = fixture();
  const c = createDragControl();
  c.bind(host);
  const r = createDragRoute(c, session);
  assert.equal(r.move(ev(10 + 62, 20 + 100)), false);
});
