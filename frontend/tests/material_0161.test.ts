// `specs/0161-cnc-output` slice 9 (criteria 106, 109, 110; UX notes 24): the CNC play bar's
// Material toggle and "Removed" readout, the map warning's "line n" button and the markers as
// the session writes them.
import assert from "node:assert/strict";
import { test } from "node:test";

import { asTarget, decodeMaterialMarkersText, decodePlayView } from "../src/lib/outputView.ts";

const bar = { fraction: 0.5, playing: false, readout: "1 min of 2 min · Z −3.00 mm", enabled: true };

test("c106 c109 a CNC play bar carries Material, its build and the removed volume", () => {
  const view = decodePlayView({ ...bar, material: { on: true, building: false, removed: "Removed: 12.4 cm³" } });
  assert.deepEqual(view?.material, { on: true, building: false, removed: "Removed: 12.4 cm³", threeD: false });
  const off = decodePlayView({ ...bar, material: { on: false, building: true, removed: null } });
  assert.deepEqual(off?.material, { on: false, building: true, removed: null, threeD: false });
  assert.equal(decodePlayView(bar)?.material, null, "a laser bar has none");
});

test("c110 a map warning's line moves the slider to its move", () => {
  assert.deepEqual(asTarget({ kind: "move", index: 412 }), { kind: "move", index: 412 });
  assert.equal(asTarget({ kind: "move", index: -1 }), null);
  assert.deepEqual(decodeMaterialMarkersText('[{"x":10,"y":20.5,"text":"Rapid into material at line 412","move":7}]'), [
    { x: 10, y: 20.5, text: "Rapid into material at line 412", move: 7 },
  ]);
  assert.deepEqual(decodeMaterialMarkersText("[{\"x\":1}]"), []);
  assert.deepEqual(decodeMaterialMarkersText("broken"), []);
});

test("c116 the 3D toggle's state rides on Material", () => {
  const view = decodePlayView({ ...bar, material: { on: true, building: false, removed: null, threeD: true } });
  assert.equal(view?.material?.threeD, true);
  const odd = decodePlayView({ ...bar, material: { on: true, building: false, removed: null, threeD: "yes" } });
  assert.equal(odd?.material?.threeD, false);
});
