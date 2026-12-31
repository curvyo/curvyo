// `specs/0140-laser-positioning` UX review F1: the frame capabilities of the page (`frameLoop`,
// `framePowerCap`) follow the controller the machine has attached now, not the one of the last
// connection test. Since `specs/0177` the profile's machine in `Machines` carries them, and the
// connector tells a new list when they change: nothing is dialled for it.
import assert from "node:assert/strict";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";
import { setConnectorMachines } from "../src/lib/connectorMachine.ts";
import type { ControllerInfo } from "../src/lib/connectorText.ts";

const STATUS = { type: "Status", state: { name: "Idle" }, job: null, position: null, alarm: null };
const GRBL: ControllerInfo = { name: "GRBL", firmware: "1.1h" };
const OTHER: ControllerInfo = { name: "Marlin", firmware: "2.1" };
const MINE = "11111111-1111-4111-8111-111111111111";
const ITS_NEIGHBOUR = "22222222-2222-4222-8222-222222222222";
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

type Machine = { controller: ControllerInfo | null; frameLoop: boolean; framePowerCap: number };

/** A store whose `connector_test` answers with what the machine takes at the time. */
function rig(first: Machine) {
  setConnectorMachines([{ id: "p", connection: { machine_id: MINE } }]);
  const now = first;
  let tests = 0;
  let push: (payload: unknown) => void = () => undefined;
  const store = createLinkStore({
    invoke: (async (command: string) => {
      if (command === "connector_pairing") return { kind: "paired", connectorName: "navi", fingerprint: "AA" };
      if (command === "connector_test") {
        tests += 1;
        return {
          kind: "connected",
          controller: now.controller?.name ?? null,
          controllerInfo: now.controller,
          protocol: 2,
          version: "1",
          connectorName: "navi",
          status: STATUS,
          frameLoop: now.frameLoop,
          framePowerCap: now.framePowerCap,
        };
      }
      return undefined;
    }) as never,
    listen: (async (_event: string, handler: (e: { payload: unknown }) => void) => {
      push = (payload) => handler({ payload });
      return () => undefined;
    }) as never,
  });
  return {
    store,
    tests: () => tests,
    controller: (controller: ControllerInfo | null) => push({ profileId: "p", kind: "controller", controller }),
    list: (id: string, looped: boolean, cap: number) => {
      const frame = { looped, power_cap_permille: cap };
      const other = { id: id === MINE ? ITS_NEIGHBOUR : MINE, name: "Other", kind: "fake", state: { name: "Idle" } };
      const unchanged = { looped: true, power_cap_permille: 50 };
      push({ profileId: "p", kind: "machines", machines: [{ ...other, frame: unchanged }, { ...other, id, frame }] });
    },
  };
}

test("F1: a controller that attaches after the test brings its frame capabilities", async () => {
  const r = rig({ controller: null, frameLoop: false, framePowerCap: 0 });
  r.store.acquire("p", "laser.local:7447", true);
  await flush();
  assert.equal(r.store.get("p").frameLoop, false);
  assert.equal(r.store.get("p").framePowerCap, 0);
  r.list(MINE, true, 50);
  r.controller(GRBL);
  await flush();
  assert.equal(r.store.get("p").frameLoop, true);
  assert.equal(r.store.get("p").framePowerCap, 50);
  assert.deepEqual(r.store.get("p").controller, GRBL);
});

test("F1: a changed controller brings its own frame capabilities, a detached one takes them back", async () => {
  const r = rig({ controller: GRBL, frameLoop: true, framePowerCap: 50 });
  r.store.acquire("p", "laser.local:7447", true);
  await flush();
  assert.equal(r.store.get("p").frameLoop, true);
  r.list(MINE, false, 0);
  r.controller(OTHER);
  await flush();
  assert.equal(r.store.get("p").frameLoop, false);
  assert.equal(r.store.get("p").framePowerCap, 0);
  r.list(MINE, true, 50);
  r.controller(GRBL);
  await flush();
  assert.equal(r.store.get("p").frameLoop, true);
  r.list(MINE, false, 0);
  r.controller(null);
  await flush();
  assert.equal(r.store.get("p").frameLoop, false);
  assert.equal(r.store.get("p").framePowerCap, 0);
  assert.equal(r.store.get("p").controller, null);
});

test("F1: a controller event asks the connector nothing", async () => {
  const r = rig({ controller: GRBL, frameLoop: true, framePowerCap: 50 });
  r.store.acquire("p", "laser.local:7447", true);
  await flush();
  const before = r.tests();
  r.controller({ ...GRBL, settings: { laser_mode: true, s_max: 1000, travel: null } });
  await flush();
  assert.equal(r.tests(), before);
  assert.equal(r.store.get("p").frameLoop, true);
});

test("F1: a changed controller of another machine leaves this one's capabilities", async () => {
  const r = rig({ controller: GRBL, frameLoop: true, framePowerCap: 50 });
  r.store.acquire("p", "laser.local:7447", true);
  await flush();
  r.list(ITS_NEIGHBOUR, false, 0);
  assert.equal(r.store.get("p").frameLoop, true);
  assert.equal(r.store.get("p").framePowerCap, 50);
});
