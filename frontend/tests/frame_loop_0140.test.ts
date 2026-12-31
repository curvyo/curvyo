// `specs/0140-laser-positioning` slice 3a: the Loop toggle's cause (LP3), the state words while
// this app loops (LP4), the kept outline's second line (LP5) and when a replacement goes out
// (adrs P2: only a changed frame text, never a page that cannot be framed).
import assert from "node:assert/strict";
import { test } from "node:test";

import { type LinkEntry, type LinkHost, createLinkStore } from "../src/lib/connectorLink.ts";
import { type JobState, type StatusMessage } from "../src/lib/connectorText.ts";
import { LOOP_KEEP_MS, loopCause, loopOutside, loopStateText, replacementOf } from "../src/lib/frameControls.ts";

const status = (state: JobState, extra: Partial<StatusMessage> = {}): StatusMessage => ({
  type: "Status",
  state,
  job: null,
  position: null,
  alarm: null,
  ...extra,
});
const host: LinkHost = { invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => undefined) };
const entry = (s: StatusMessage | null, extra: Partial<LinkEntry> = {}): LinkEntry => ({
  ...createLinkStore(host).get("x"),
  link: "paired",
  status: s,
  ...extra,
});
const framing = status({ name: "Framing" });

test("Loop greys only for a connector that answered without the loop", () => {
  assert.equal(loopCause(entry(status({ name: "Idle" }))), "Needs a newer connector");
  assert.equal(loopCause(entry(status({ name: "Idle" }), { frameLoop: true })), null);
  // Before the first answer nothing is known: no cause yet, Frame is greyed by its own.
  assert.equal(loopCause(entry(null)), null);
  // It moves nothing by itself: a running job or an alarm never greys it.
  for (const name of ["Running", "Alarm", "Framing"] as const) {
    assert.equal(loopCause(entry(status({ name } as JobState), { frameLoop: true })), null, name);
  }
});

test("the state line reads Framing · loop, then Framing · last lap, and the plain line otherwise", () => {
  assert.equal(loopStateText(framing, "looping"), "Framing · loop");
  assert.equal(loopStateText(framing, "lastLap"), "Framing · last lap");
  assert.equal(loopStateText(framing, "off"), null);
  assert.equal(loopStateText(status({ name: "Idle" }), "looping"), null);
  assert.equal(loopStateText(null, "looping"), null);
});

test("the kept outline's line shows for a travel refusal or a page cause while looping only", () => {
  const fits = { enabled: true, cause: null };
  const out = { enabled: false, cause: "Outside the work area" };
  assert.equal(loopOutside(framing, "looping", fits), false);
  assert.equal(loopOutside(framing, "looping", out), true);
  assert.equal(loopOutside(status({ name: "Framing" }, { detail: "Outside the travel by 50 mm" }), "looping", fits), true);
  assert.equal(loopOutside(framing, "lastLap", out), false);
  assert.equal(loopOutside(status({ name: "Idle" }), "looping", out), false);
});

test("a replacement goes out only for a changed frame text", () => {
  const a = new TextEncoder().encode("G0 X0 Y0\n");
  const b = new TextEncoder().encode("G0 X1 Y0\n");
  assert.equal(replacementOf(a, a.slice()), null);
  assert.equal(replacementOf(a, undefined), null);
  assert.equal(replacementOf(a, b), b);
  assert.equal(replacementOf(null, a), a);
});

test("the keep-alive is well inside the connector's 1 s lease", () => {
  assert.ok(LOOP_KEEP_MS * 3 < 1000);
});
