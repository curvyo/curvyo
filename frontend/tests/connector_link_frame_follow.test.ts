// `specs/0140-laser-positioning` UX review F1: the frame capabilities of the page (`frameLoop`,
// `framePowerCap`, from `Welcome.frame`) follow the controller the connector has attached now, not
// the one of the last connection test. The hub builds `Welcome.frame` from the controller of that
// moment, so a `controller` watch event re-reads it.
import assert from "node:assert/strict";
import { test } from "node:test";

import { createLinkStore } from "../src/lib/connectorLink.ts";
import type { ControllerInfo } from "../src/lib/connectorText.ts";

const STATUS = { type: "Status", state: { name: "Idle" }, job: null, position: null, alarm: null };
const GRBL: ControllerInfo = { name: "GRBL", firmware: "1.1h" };
const OTHER: ControllerInfo = { name: "Marlin", firmware: "2.1" };
const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

type Welcome = { controller: ControllerInfo | null; frameLoop: boolean; framePowerCap: number };

/** A store whose `connector_test` answers with the `welcome` that is current at the time. */
function rig(first: Welcome) {
  let welcome = first;
  let tests = 0;
  let push: (payload: unknown) => void = () => undefined;
  const store = createLinkStore({
    invoke: (async (command: string) => {
      if (command === "connector_pairing") return { kind: "paired", connectorName: "navi", fingerprint: "AA" };
      if (command === "connector_test") {
        tests += 1;
        return {
          kind: "connected",
          controller: welcome.controller?.name ?? null,
          controllerInfo: welcome.controller,
          protocol: 2,
          version: "1",
          connectorName: "navi",
          status: STATUS,
          frameLoop: welcome.frameLoop,
          framePowerCap: welcome.framePowerCap,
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
    set: (next: Welcome) => (welcome = next),
    controller: (controller: ControllerInfo | null) => push({ profileId: "p", kind: "controller", controller }),
  };
}

test("F1: a controller that attaches after the test brings its frame capabilities", async () => {
  const r = rig({ controller: null, frameLoop: false, framePowerCap: 0 });
  r.store.acquire("p", "laser.local:7447", true);
  await flush();
  assert.equal(r.store.get("p").frameLoop, false);
  assert.equal(r.store.get("p").framePowerCap, 0);
  r.set({ controller: GRBL, frameLoop: true, framePowerCap: 50 });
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
  r.set({ controller: OTHER, frameLoop: false, framePowerCap: 0 });
  r.controller(OTHER);
  await flush();
  assert.equal(r.store.get("p").frameLoop, false);
  assert.equal(r.store.get("p").framePowerCap, 0);
  r.set({ controller: GRBL, frameLoop: true, framePowerCap: 50 });
  r.controller(GRBL);
  await flush();
  assert.equal(r.store.get("p").frameLoop, true);
  r.set({ controller: null, frameLoop: false, framePowerCap: 0 });
  r.controller(null);
  await flush();
  assert.equal(r.store.get("p").frameLoop, false);
  assert.equal(r.store.get("p").framePowerCap, 0);
  assert.equal(r.store.get("p").controller, null);
});

test("F1: the same controller again asks the connector nothing", async () => {
  const r = rig({ controller: GRBL, frameLoop: true, framePowerCap: 50 });
  r.store.acquire("p", "laser.local:7447", true);
  await flush();
  const before = r.tests();
  r.controller({ ...GRBL, settings: { laser_mode: true, s_max: 1000, travel: null } });
  await flush();
  assert.equal(r.tests(), before);
  assert.equal(r.store.get("p").frameLoop, true);
});

test("F1: a late answer of an older controller does not overwrite the newer one", async () => {
  const r = rig({ controller: null, frameLoop: false, framePowerCap: 0 });
  r.store.acquire("p", "laser.local:7447", true);
  await flush();
  r.set({ controller: GRBL, frameLoop: true, framePowerCap: 50 });
  r.controller(GRBL);
  r.set({ controller: null, frameLoop: false, framePowerCap: 0 });
  r.controller(null);
  await flush();
  assert.equal(r.store.get("p").frameLoop, false);
  assert.equal(r.store.get("p").controller, null);
});
