// `specs/3q0n-machine-setup-and-jog` slice 16: the Probe section as far as the shell decides it: the
// request the options make, the readings of the session's replies, the press and its first cause,
// the answers of a leg as events, and the wiring a source check can see (the leg goes through the one
// host command, no hint labels, no success notice, Apply is the points path's own press). The rules
// (the cycles, the geometry, the keep-out check, the proposal) are Rust's and tested there.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
  DEFAULT_OPTIONS,
  checklist,
  cycleRequest,
  decodeDefaults,
  decodeStep,
  decodeView,
  differenceText,
  eventOf,
  mmText,
  number,
  pressCause,
  pressLabel,
  requestJson,
} from "../src/lib/probeView.ts";

const source = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");

test("s16_c01 the cycle requests follow the options and a missing number starts nothing", () => {
  assert.deepEqual(cycleRequest({ ...DEFAULT_OPTIONS, cycle: "edge", toward: "y-" }), { kind: "edge", axis: "y", sign: "minus" });
  assert.deepEqual(cycleRequest({ ...DEFAULT_OPTIONS, cycle: "corner", corner: "br" }), { kind: "corner", x: "minus", y: "minus" });
  assert.deepEqual(cycleRequest({ ...DEFAULT_OPTIONS, cycle: "z", plate: false }), { kind: "z", on: "stock_top" });
  assert.equal(cycleRequest({ ...DEFAULT_OPTIONS, cycle: "centre", diameter: "" }), null);
  assert.deepEqual(cycleRequest({ ...DEFAULT_OPTIONS, cycle: "centre", diameter: "12,5" }), { kind: "centre", diameter: 12.5, inside: true });
  assert.equal(number(" 3,25 "), 3.25);
  assert.equal(number("x"), null);
});

test("s16_c01 the request carries the profile's feed and plate, the tip as typed and never a guessed tip", () => {
  const defaults = { available: true, feed: 100, plate: 15 };
  const json = requestJson({ ...DEFAULT_OPTIONS, tip: "" }, defaults, [1, 2, 3], null);
  const request = JSON.parse(json ?? "{}") as Record<string, unknown>;
  assert.equal(request.tip_diameter, null);
  assert.equal(request.feed, 100);
  assert.equal(request.plate, 15);
  assert.deepEqual(request.head, [1, 2, 3]);
  assert.equal(request.work_offset, null);
});

test("s16_c01 only a profile with its Probe switch has a section", () => {
  assert.equal(decodeDefaults('{"available":false}'), null);
  assert.equal(decodeDefaults("not json"), null);
  assert.deepEqual(decodeDefaults('{"available":true,"feed":100,"plate":15}'), { available: true, feed: 100, plate: 15 });
});

test("s16_c02 the first cause greys the press in the order of the section's rules", () => {
  const base = { linkCause: null, state: "Idle", homeFirst: false, needsTip: true, tipTyped: true, confirmed: true, running: false };
  assert.equal(pressCause(base), null);
  assert.equal(pressCause({ ...base, linkCause: "Not connected", running: true }), "Not connected");
  assert.equal(pressCause({ ...base, running: true }), "Probing");
  assert.equal(pressCause({ ...base, state: "Running" }), "A job is running");
  assert.equal(pressCause({ ...base, state: "Alarm" }), "The machine is in Alarm");
  assert.equal(pressCause({ ...base, homeFirst: true }), "Home first");
  assert.equal(pressCause({ ...base, tipTyped: false }), "Type the tip diameter");
  assert.equal(pressCause({ ...base, tipTyped: false, needsTip: false }), null);
  assert.equal(pressCause({ ...base, confirmed: false }), "Not everything confirmed");
});

test("s16_c09 the press reads Probe for one leg, Run leg n for several and Run again after the end", () => {
  const leg = (state: "waiting" | "current" | "done") => ({ label: "x", detail: "", state });
  const view = (legs: ReturnType<typeof leg>[], extra = {}) => ({
    started: true,
    legs,
    contacts: [],
    offer: null,
    failure: null,
    refusal: null,
    running: false,
    ...extra,
  });
  assert.equal(pressLabel(view([leg("current")]), DEFAULT_OPTIONS), "Probe");
  assert.equal(pressLabel(view([leg("done"), leg("done"), leg("current")]), DEFAULT_OPTIONS), "Run leg 3");
  assert.equal(pressLabel(view([leg("done")], { offer: { zeros: [], diameter: null, repeatability: 0.05 } }), DEFAULT_OPTIONS), "Run again");
  assert.equal(pressLabel(null, DEFAULT_OPTIONS), "Probe");
});

test("s16_c04 every answer of a leg is one event of the session", () => {
  assert.deepEqual(eventOf({ kind: "contact", at: [1, 2, 3] }), { kind: "contact", at: [1, 2, 3] });
  assert.deepEqual(eventOf({ kind: "error", code: "ProbeClosed" }), { kind: "ended", cause: "closed" });
  assert.deepEqual(eventOf({ kind: "ended", text: "Stopped." }), { kind: "ended", cause: "stopped" });
  assert.deepEqual(eventOf({ kind: "ended", cause: "lost", text: "" }), { kind: "ended", cause: "lost" });
  assert.deepEqual(eventOf({ kind: "ended", text: "Probe fail (alarm 5)" }), { kind: "ended", cause: "no_contact", text: "Probe fail (alarm 5)" });
  assert.deepEqual(eventOf({ kind: "ended", text: "Controller state: Hold." }), { kind: "ended", cause: "alarm", text: "Controller state: Hold." });
  assert.equal(eventOf({ kind: "error", code: "WrongState", message: "Not idle." }).cause, "alarm");
});

test("s16_c01 the checklist names the plate or the probe and says when fixtures are not checked", () => {
  assert.deepEqual(checklist({ ...DEFAULT_OPTIONS, cycle: "edge" }, false), ["The spindle is off.", "The touch probe is in the spindle and connected."]);
  assert.equal(checklist({ ...DEFAULT_OPTIONS, cycle: "z", plate: true }, false)[1], "The plate is in place and the clip is on the tool.");
  assert.equal(checklist(DEFAULT_OPTIONS, true)[2], "Fixtures not checked");
});

test("s16_c08 the numbers read with a true minus and a signed difference", () => {
  assert.equal(mmText(-257.4), "−257.400");
  assert.equal(mmText(12.5), "12.500");
  assert.equal(differenceText(7.412), "+7.412 mm");
  assert.equal(differenceText(-0.12), "−0.120 mm");
});

test("s16_c01 the session's replies are read and a reply that is not one is nothing", () => {
  assert.equal(decodeView("null"), null);
  assert.equal(decodeView('{"started":false}'), null);
  assert.deepEqual(decodeStep("{"), {});
  const step = decodeStep('{"send":{"type":"Probe","axis":"X","direction":"plus","max_travel":20,"feed":100}}');
  assert.equal(step.send?.axis, "X");
});

test("s16_c03 a leg goes through the one host command and nothing else writes to the controller", () => {
  const hook = source("hooks/useProbe.ts");
  assert.match(hook, /invoke<LegAnswer>\("connector_probe"/);
  assert.match(hook, /"connector_path_hold"/);
  assert.doesNotMatch(hook, /connector_command/);
  // Apply is the points path's own press: one SetPoint through `points.set`.
  assert.match(hook, /points\.set\(out\.set_point\.key, out\.set_point\.how\)/);
});

test("s16_c01 the section has no hint labels and no success notice, and nothing pops open", () => {
  const section = source("components/machinePane/ProbeSection.tsx");
  assert.doesNotMatch(section, /Tip:|Hint|toast|notify|Done\b|Dialog|Popover/);
  assert.match(section, /aria-labelledby="jog-probe-heading"/);
  assert.match(section, /aria-label="Probe legs"/);
  assert.match(section, /aria-current=/);
  const tab = source("components/machinePane/JogTab.tsx");
  assert.ok(tab.indexOf("<ProbeSection") < tab.indexOf("<PointsSection"), "Probe sits between Move and Points");
});
