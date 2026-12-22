// `specs/yccg-cloud/adrs.md` note 2026-12-17, decision 6 (c1 UX pass 3, N12): a workspace switch
// waits for a save in flight, then holds the project gate until the new document is open; a save
// asked meanwhile is refused.
import assert from "node:assert/strict";
import { test } from "node:test";

import { createBusyGate } from "../src/lib/busyGate.ts";

/** The project as the switch and the save see it. */
function fakeProject() {
  const gate = createBusyGate();
  const log: string[] = [];
  let open = "old";
  let finishSave: () => void = () => undefined;
  const save = async (): Promise<string> => {
    if (!gate.enter()) {
      log.push("save refused");
      return "cancelled";
    }
    const saving = open;
    await new Promise<void>((resolve) => {
      finishSave = resolve;
    });
    log.push(`write ${saving}`, `markSaved ${open}`);
    gate.leave();
    return "saved";
  };
  const switchTo = async (next: string) => {
    log.push("switch asked");
    const release = await gate.acquire();
    try {
      log.push("resetToEmpty", "adopt");
      open = next;
      log.push(`openDocument ${next}`);
    } finally {
      release();
    }
  };
  return { gate, log, save, switchTo, finish: () => finishSave() };
}

test("a save in flight finishes on the old project before the switch opens the new document", async () => {
  const p = fakeProject();
  const saved = p.save();
  const switched = p.switchTo("new");
  // The switch began while the save was writing: it waits.
  await Promise.resolve();
  assert.deepEqual(p.log, ["switch asked"]);
  p.finish();
  assert.equal(await saved, "saved");
  await switched;
  assert.deepEqual(p.log, ["switch asked", "write old", "markSaved old", "resetToEmpty", "adopt", "openDocument new"]);
  assert.equal(p.gate.isBusy(), false);
});

test("a save asked while a switch holds the gate is refused, not queued", async () => {
  const gate = createBusyGate();
  const release = await gate.acquire();
  assert.equal(gate.enter(), false);
  release();
  release();
  assert.equal(gate.isBusy(), false, "a release frees once");
  assert.equal(gate.enter(), true);
});

test("two switches take the gate one after the other", async () => {
  const gate = createBusyGate();
  const order: string[] = [];
  const first = await gate.acquire();
  const second = gate.acquire().then((release) => {
    order.push("second");
    release();
  });
  order.push("first");
  first();
  await second;
  assert.deepEqual(order, ["first", "second"]);
  assert.equal(gate.isBusy(), false);
});
