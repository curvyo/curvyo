// `specs/0140-laser-positioning` slice 3b: the Frame power as the maker reads it (LP10), the
// cause that greys a powered frame on a connector that takes no frame power (criterion 2), the
// state line of a powered frame and the cap the connector announces.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type LinkEntry, type LinkHost, createLinkStore } from "../src/lib/connectorLink.ts";
import { type JobState, type StatusMessage } from "../src/lib/connectorText.ts";
import { framePowerCause, framePowerText, loopStateText, takesFramePower } from "../src/lib/frameControls.ts";

const status = (state: JobState): StatusMessage => ({ type: "Status", state, job: null, position: null, alarm: null });
const host: LinkHost = { invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => undefined) };
const entry = (s: StatusMessage | null, extra: Partial<LinkEntry> = {}): LinkEntry => ({
  ...createLinkStore(host).get("x"),
  link: "paired",
  status: s,
  ...extra,
});
const idle = status({ name: "Idle" });
const framing = status({ name: "Framing" });

test("LP10: the power reads in tenths of a percent, nothing at 0 %", () => {
  assert.equal(framePowerText(10), "laser 1.0 %");
  assert.equal(framePowerText(13), "laser 1.3 %");
  assert.equal(framePowerText(50), "laser 5.0 %");
  assert.equal(framePowerText(0), null);
});

test("criterion 2: a powered frame greys on an older connector and on a controller with no cap", () => {
  // A new link knows no cap: an older connector until it answers with one.
  assert.equal(createLinkStore(host).get("x").framePowerCap, null);
  assert.equal(framePowerCause(entry(idle), 10), "Frame power needs a newer connector");
  const smoothie = { name: "Smoothieware", firmware: "edge" } as LinkEntry["controller"];
  assert.equal(framePowerCause(entry(idle, { framePowerCap: 0, controller: smoothie }), 10), "No frame power for Smoothieware yet");
  assert.equal(framePowerCause(entry(idle, { framePowerCap: 50 }), 10), null);
  assert.ok(takesFramePower(entry(idle, { framePowerCap: 50 })));
  assert.ok(!takesFramePower(entry(idle, { framePowerCap: 0 })));
  // At 0 % nothing changes: today's frame goes out everywhere.
  assert.equal(framePowerCause(entry(idle), 0), null);
  // No controller yet or no answer yet: Frame names its own cause.
  assert.equal(framePowerCause(entry(status({ name: "NoController" }), { framePowerCap: 0 }), 10), null);
  assert.equal(framePowerCause(entry(null), 10), null);
});

test("LP10: every Framing line of this app's held frame names its power; 0 % reads as today", () => {
  assert.equal(loopStateText(framing, "once", 10), "Framing · laser 1.0 %");
  assert.equal(loopStateText(framing, "looping", 10), "Framing · loop · laser 1.0 %");
  assert.equal(loopStateText(framing, "lastLap", 13), "Framing · last lap · laser 1.3 %");
  assert.equal(loopStateText(framing, "looping", 0), "Framing · loop");
  assert.equal(loopStateText(framing, "once", 0), null);
  assert.equal(loopStateText(framing, "off", 10), null, "another app's frame is not named");
  assert.equal(loopStateText(idle, "once", 10), null);
});
