// `specs/bkdk-canonical-machine-interface` slice 4, step L7 (S4-C9, S4-C10; UX 9.2, 9.3, 9.4): the Output pick's
// rows carry their whole second line and the chosen row's conflicts, and a Smoothieware laser connector is
// a controller whose motion Curvyo does not drive yet, by either of its keys.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type LinkEntry, createLinkStore } from "../src/lib/connectorLink.ts";
import { type ControllerInfo } from "../src/lib/connectorText.ts";
import { notForController, withoutMotion } from "../src/lib/machineControls.ts";
import { decodeMachinesView } from "../src/lib/machinesView.ts";

const view = (rows: unknown[], extra: unknown[] = []) =>
  JSON.stringify({
    sections: [
      {
        family: "laser",
        process: "curvyo.laser",
        word: "Laser",
        active: true,
        rows: [
          {
            id: "m1",
            name: "Diode 20",
            line2: "400 × 400 mm · Smoothieware",
            builtin: false,
            fields: [{ key: "output", label: "Output", value: "smoothie", unit: "", kind: "pick", rows }, ...extra],
          },
        ],
      },
    ],
  });

test("s4 9.2: a pick row keeps its whole second line and only the chosen row's conflicts", () => {
  const decoded = decodeMachinesView(
    view([
      { id: "grbl", name: "GRBL", detail: "" },
      {
        id: "smoothie",
        name: "Smoothieware",
        detail: "",
        status: "Untested on hardware · no air assist yet",
        status_full: "Untested on hardware, Smoothieware has no air assist word yet",
        conflicts: ["Smoothieware has no air assist word yet", 3],
        selected: true,
      },
    ]),
  );
  const rows = decoded?.sections[0]?.rows[0]?.fields[0]?.rows;
  assert.deepEqual(rows, [
    { id: "grbl", name: "GRBL", detail: "" },
    {
      id: "smoothie",
      name: "Smoothieware",
      detail: "",
      status: "Untested on hardware · no air assist yet",
      statusFull: "Untested on hardware, Smoothieware has no air assist word yet",
      conflicts: ["Smoothieware has no air assist word yet"],
      selected: true,
    },
  ]);
});

test("s4 9.3: Max power greyed by the dialect keeps its cause and its value", () => {
  const decoded = decodeMachinesView(
    view([], [{ key: "max_power", label: "Max power", value: "1", unit: "S", kind: "number", greyed: "Set by the dialect" }]),
  );
  const field = decoded?.sections[0]?.rows[0]?.fields[1];
  assert.equal(field?.greyed, "Set by the dialect");
  assert.equal(field?.value, "1");
});

const entry = (name: string, keys: string[]): LinkEntry => ({
  ...createLinkStore({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => undefined) }).get("x"),
  link: "paired",
  controller: { name, firmware: "", dialect_keys: keys } as ControllerInfo,
});

test("s4 9.4: laser-smoothie is Smoothieware in the one table, laser-fluidnc is a GRBL machine", () => {
  assert.equal(withoutMotion(entry("Anything", ["laser-smoothie"])), "Smoothieware");
  assert.equal(notForController(entry("Anything", ["mill-smoothie", "laser-smoothie"])), "Not for Smoothieware yet");
  assert.equal(withoutMotion(entry("GRBL", ["mill-grbl", "laser-grbl", "laser-fluidnc"])), null);
});
