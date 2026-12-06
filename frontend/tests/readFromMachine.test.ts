import assert from "node:assert/strict";
import { test } from "node:test";

import type { LinkEntry } from "../src/lib/connectorLink.ts";
import { type ReadAnswer, readCause, readJson, readStatusText, refusalText } from "../src/lib/readFromMachine.ts";

const ORTUR = {
  laser_mode: true,
  s_max: 1000,
  travel: [410, 400] as [number, number],
  rapid: { x: 20040, y: 20040, z: 600 },
  acceleration: { x: 2000, y: 1800 },
};

function entry(patch: Partial<LinkEntry>): LinkEntry {
  return {
    link: "paired",
    readError: null,
    lost: false,
    status: null,
    controller: { name: "GRBL", firmware: "1.1f", dialect: "gcode", settings: ORTUR },
    ...patch,
  } as LinkEntry;
}


test("Read from machine: takes Rapid, Acceleration, laser mode, max power and the travel", () => {
    assert.deepEqual(JSON.parse(readJson(ORTUR)), {
      rapid_x: 20040,
      rapid_y: 20040,
      acceleration_x: 2000,
      acceleration_y: 1800,
      laser_mode: true,
      s_max: 1000,
      travel: [410, 400],
    });
  });

test("Read from machine: leaves a value the controller did not report out, never zero", () => {
    const json = JSON.parse(readJson({ laser_mode: null, s_max: null, travel: null, rapid: { x: 6000 } }));
    assert.deepEqual(json, { rapid_x: 6000 });
  });

test("Read from machine: names the cause a press is greyed for", () => {
    assert.equal(readCause(entry({})), null);
    assert.equal(readCause(entry({ link: "not_paired" })), "Not paired");
    assert.equal(readCause(entry({ lost: true })), "Connection lost");
    assert.equal(readCause(entry({ controller: null })), "No controller found");
    assert.equal(
      readCause(entry({ controller: { name: "HPGL", firmware: "", dialect: "hpgl" } })),
      "Not available for this controller",
    );
    assert.equal(readCause(entry({ status: { state: { name: "Running" } } as LinkEntry["status"] })), "A job is running");
  });

test("Read from machine: words the failures and says nothing of a good read", () => {
    const text = (answer: ReadAnswer) => refusalText(answer);
    assert.equal(text({ kind: "refused", message: "x" }), "Not read: a job is running.");
    assert.equal(text({ kind: "failed", message: "x" }), "Not read: no answer from the controller.");
    assert.equal(text({ kind: "notAvailable", why: "oldConnector" }), "Not read: the connector is too old.");
    const none = { laser_mode: null, s_max: null, travel: null };
    assert.equal(text({ kind: "read", settings: none }), "Not read: the controller reported no values this app uses.");
    // A partial read is a success (LQ16), whichever single value comes back.
    for (const part of [{ laser_mode: false }, { s_max: 255 }, { travel: [300, 200] as [number, number] }, { rapid: { x: 6000 } }]) {
      assert.equal(text({ kind: "read", settings: { ...none, ...part } }), null);
    }
    assert.equal(text({ kind: "read", settings: ORTUR }), null);
    assert.equal(
      readStatusText(ORTUR),
      "Read from machine: Rapid 20040, 20040 mm/min; Acceleration 2000, 1800 mm/s²; laser mode on; max power 1000 S; work area 410 x 400 mm.",
    );
  });

test("Read from machine: the sentence leaves out what the controller did not report", () => {
  assert.equal(
    readStatusText({ laser_mode: false, s_max: null, travel: null, rapid: { x: 6000 }, acceleration: { y: 400 } }),
    "Read from machine: Rapid 6000 mm/min; Acceleration 400 mm/s²; laser mode off.",
  );
});
