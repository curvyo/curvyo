// Acceptance tests of `specs/bkdk` slice 1, step 6 at the shell: the LinuxCNC words of
// `ux-notes.md` 1.2 to 1.4 and S1-C29 / S1-C31 / S1-C42 that the shell and the connector show. The
// words are looked up in the non-test sources (the rules are Rust's; the shell shows their words).
// Written by the tester from the spec before reading the diff. A missing word is a finding.
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const ROOTS = [
  "../src",
  "../../curvyo-app/src",
  "../../curvyo-connector-io/src",
  "../../curvyo-connector-core/src",
  "../../curvyo-editor-wasm/src",
];

function walk(dir: string, out: string[]): void {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      if (name !== "tests" && name !== "node_modules" && name !== "wasm-bindings") walk(path, out);
    } else if (/\.(ts|tsx|rs)$/.test(name) && !/test/i.test(name)) {
      out.push(readFileSync(path, "utf8"));
    }
  }
}

const SOURCE: string = (() => {
  const files: string[] = [];
  for (const root of ROOTS) walk(fileURLToPath(new URL(root, import.meta.url)), files);
  return files.join("\n");
})();

const has = (words: string) => SOURCE.includes(words);

test("s1c29 the Send to machine words exist for a LinuxCNC page", () => {
  assert.ok(has("Send to machine and start"), "the send words of ux-notes 1.3");
});

test("ux 1.2 the body line of a LinuxCNC machine is Tool change · Controller does this", () => {
  // DECIDED (closing round 1): the row is a label and a value, shown with a dot between them; the
  // view JSON of both is asserted in `change_setup_tests.rs` ("label":"Tool change","value":"Controller does this").
  assert.ok(has('"Tool change"') && has("Controller does this"), "the body line is not in the source");
});

test("ux 1.4 Home, Jog and Frame are greyed Not for LinuxCNC yet, and the words exist", () => {
  assert.ok(has("Not for LinuxCNC yet"));
});

test("ux 1.4 Resume is greyed Confirm the tool change at the controller during the wait", () => {
  assert.ok(has("Confirm the tool change at the controller"));
});

test("ux 1.4 the wait line is Paused at line n: Waiting for the tool change at the controller", () => {
  assert.ok(has("Waiting for the tool change at the controller"));
  assert.ok(has("Paused at line"));
});

test("S1-C42 Start is greyed Controller state: Machine off, or E-stop for a machine in E-stop", () => {
  assert.ok(has("Controller state: "), "the cause prefix");
  assert.ok(has("Machine off"), "the Machine off cause word");
  assert.ok(has("E-stop"), "the E-stop cause word");
});

test("S1-C42 a NAK shows Not started: No control of LinuxCNC", () => {
  assert.ok(has("No control of LinuxCNC"));
});

test("ux 1.3 Send greyed: This connector drives a LinuxCNC machine (a GRBL page)", () => {
  assert.ok(has("This connector drives a LinuxCNC machine"), "the cause is not built (plan row 21)");
});

test("ux 1.3 Send greyed: LinuxCNC takes spindle jobs only for now (a laser page)", () => {
  assert.ok(has("LinuxCNC takes spindle jobs only for now"), "the Send cause is not in the shell");
});

test("ux 1.3 Send greyed: Jobs need the Curvyo adapter on the LinuxCNC host (no INI)", () => {
  assert.ok(has("Jobs need the Curvyo adapter on the LinuxCNC host"));
});
