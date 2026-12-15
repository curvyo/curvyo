// `specs/3q0n-machine-setup-and-jog` slice 14, the closed loop: the confirm step as far as the shell
// decides it (S14-C1, C2, C4, C6, C8, C11): one component draws every proposal, the words of the
// result slot, Check again, the lost position with Home, and the request that carries the state.
// The rules (the function, the guards) are Rust's and tested there; nothing here waits on a clock.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { LOST_LINE, MILLIMETRES, WATTS, type CorrectionResult, resultLine } from "../src/lib/correctionView.ts";
import { DEFAULT_OPTIONS, pressLabel, requestJson } from "../src/lib/probeView.ts";

const source = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");
const EMPTY: CorrectionResult = { kind: "empty", measured_line: null, row: null, differ_line: null, announce: null };

test("s14_c01 one component draws every correction and the three steps use it", () => {
  assert.match(source("components/machinePane/CorrectionStep.tsx"), /Proposed correction/);
  for (const file of ["CalibrateStep", "PowerStep", "ProbeSection"]) {
    const text = source(`components/machinePane/${file}.tsx`);
    assert.match(text, /<CorrectionStep/, file);
    assert.doesNotMatch(text, /Proposed correction|Was \$\{|New \$\{|differenceText/, file);
  }
});

test("s14_c02 the result slot says Within tolerance with no row and no press", () => {
  assert.equal(resultLine({ ...EMPTY, kind: "within" }), "Within tolerance, no change proposed");
  assert.equal(resultLine(EMPTY), null);
});

test("s14_c03 the second measurement has a unit per kind and the press words are fixed", () => {
  assert.equal(MILLIMETRES.suffix, "mm");
  assert.equal(WATTS.suffix, "W");
  const text = source("components/machinePane/CorrectionStep.tsx");
  assert.match(text, /Measured again, \$\{unit\.word\}/);
  assert.match(text, /Write: Upload, Use: Check, Apply: LocateFixed/);
});

test("s14_c06 the probe press reads Check again after an Apply and Run again after a lost position", () => {
  const view = (extra = {}) => ({
    started: true,
    legs: [{ label: "x", detail: "", state: "done" as const }],
    contacts: [],
    offer: { zeros: [], diameter: null, repeatability: 0.05 },
    failure: null,
    refusal: null,
    running: false,
    lost: null,
    check_again: false,
    ...extra,
  });
  assert.equal(pressLabel(view(), DEFAULT_OPTIONS), "Run again");
  assert.equal(pressLabel(view({ check_again: true }), DEFAULT_OPTIONS), "Check again");
  assert.equal(pressLabel(view({ offer: null, lost: 1.2 }), DEFAULT_OPTIONS), "Run again");
});

test("s14_c08 a lost position says so, offers Home and proposes no value", () => {
  assert.equal(LOST_LINE, "Position lost? Home and measure again");
  assert.equal(resultLine({ ...EMPTY, kind: "lost" }), LOST_LINE);
  const text = source("components/machinePane/CorrectionStep.tsx");
  assert.match(text, /Home the machine/);
  assert.match(source("components/machinePane/ProbeSection.tsx"), /onHome=\{probe\.home\}/);
});

test("s14_c05 the probe request carries the controller's state and nothing waits on the wall clock", () => {
  const defaults = { available: true, feed: 100, plate: 15 };
  const request = JSON.parse(requestJson(DEFAULT_OPTIONS, defaults, [0, 0, 0], null, "Running") ?? "{}") as Record<string, unknown>;
  assert.equal(request.state, "Running");
  for (const file of ["hooks/useProbe.ts", "components/machinePane/CorrectionStep.tsx", "lib/correctionView.ts"]) {
    assert.doesNotMatch(source(file), /await new Promise\(\(r\) => window\.setTimeout\(r, [0-9]{4,}/, file);
  }
  assert.match(source("hooks/useProbe.ts"), /state: status\?\.state\.name/);
});

test("s14_c04 no success notice and no hint label on the confirm step", () => {
  for (const file of ["CorrectionStep", "PowerStep", "ProbeSection"]) {
    assert.doesNotMatch(source(`components/machinePane/${file}.tsx`), /toast|Notice\b|notify\(|hint=/, file);
  }
});
