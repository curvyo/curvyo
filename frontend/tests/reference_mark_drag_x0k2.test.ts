// `specs/x0k2-continue-job` criterion 36 (ux-notes 18.3, 18.4): the reference marks on the canvas. The session decides
// what a press grabs; the drag follows the pointer, one drop writes one step, Escape writes none.
import assert from "node:assert/strict";
import { test } from "node:test";

import { decodeMarksOnCanvas } from "../src/lib/outputView.ts";
import { createMarkDrag, createMarkRoute } from "../src/lib/referenceMarkDrag.ts";

function host(grabs: number) {
  const drops: [number, [number, number]][] = [];
  return { drops, at: ([x]: readonly [number, number]) => (x < 100 ? grabs : -1), drop: (index: number, at: readonly [number, number]) => drops.push([index, [at[0], at[1]]]) };
}

test("the decoder takes the session's JSON and refuses a broken one", () => {
  const drawn = decodeMarksOnCanvas('{"cut":true,"half":6,"marks":[[10,20],[30,40]]}');
  assert.deepEqual(drawn, { cut: true, half: 6, marks: [[10, 20], [30, 40]], disc: null });
  assert.equal(decodeMarksOnCanvas('{"cut":true,"half":4,"disc":4,"marks":[[10,20],[30,40]]}')?.disc, 4);
  assert.equal(decodeMarksOnCanvas("null"), null);
  assert.equal(decodeMarksOnCanvas("{"), null);
  assert.equal(decodeMarksOnCanvas('{"cut":true,"half":6,"marks":[[1,2]]}'), null);
});

test("hovering a cross makes it hot, a press anywhere else grabs nothing", () => {
  const h = host(1);
  const drag = createMarkDrag();
  drag.bind(h);
  drag.hover([50, 50]);
  assert.equal(drag.view().hot, 1);
  drag.hover([500, 50]);
  assert.equal(drag.view().hot, null);
  assert.equal(drag.down([500, 50]), false);
  assert.deepEqual(h.drops, []);
});

test("a drag follows the pointer and one drop is one write", () => {
  const h = host(0);
  const drag = createMarkDrag();
  drag.bind(h);
  assert.equal(drag.down([50, 50]), true);
  drag.move([60, 70]);
  drag.move([70, 90]);
  assert.deepEqual(drag.view().held, { index: 0, at: [70, 90] });
  assert.equal(drag.up(), true);
  assert.deepEqual(h.drops, [[0, [70, 90]]]);
  assert.equal(drag.view().held, null);
});

test("Escape puts the mark back: nothing is written", () => {
  const h = host(1);
  const drag = createMarkDrag();
  drag.bind(h);
  drag.down([50, 50]);
  drag.move([60, 70]);
  assert.equal(drag.cancel(), true);
  assert.equal(drag.up(), false);
  assert.deepEqual(h.drops, []);
  assert.equal(drag.cancel(), false, "no drag, nothing to cancel");
});

test("the route captures the held pointer and ignores another one", () => {
  const h = host(0);
  const drag = createMarkDrag();
  drag.bind(h);
  const route = createMarkRoute(drag);
  const captured: number[] = [];
  const event = (pointerId: number, x: number, y: number) => ({
    button: 0,
    isPrimary: true,
    pointerId,
    clientX: x,
    clientY: y,
    preventDefault: () => {},
    currentTarget: { getBoundingClientRect: () => ({ left: 0, top: 0 }), setPointerCapture: (id: number) => captured.push(id), releasePointerCapture: () => {} },
  });
  assert.equal(route.down(event(7, 50, 50)), true);
  assert.deepEqual(captured, [7]);
  assert.equal(route.move(event(8, 90, 90)), false, "another pointer is not the drag's");
  assert.equal(route.move(event(7, 80, 90)), true);
  assert.equal(route.up(event(7, 80, 90)), true);
  assert.deepEqual(h.drops, [[0, [80, 90]]]);
  assert.equal(route.up(event(7, 80, 90)), false);
});
