// `specs/3q0n-machine-setup-and-jog` slice 16, the white screen on the Jog tab: `useWorkbenches`
// builds a new `machines` object on every App render and `probeEnd` is a session command that
// draws the App again, so a cleanup that depends on `machines` runs on every render and draws
// again: an endless loop. The cleanup that ends the probe must depend on the profile only.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

const SRC = path.resolve(import.meta.dirname, "..", "src");

test("the Probe section ends its cycle in a cleanup that does not depend on the `machines` object", () => {
  const text = readFileSync(path.join(SRC, "hooks", "useProbe.ts"), "utf8");
  const at = text.indexOf(".probeEnd(profileId)");
  assert.ok(at > 0, "useProbe ends the cycle with probeEnd");
  const effectStart = text.lastIndexOf("useEffect(", at);
  const deps = /\},\s*\[([^\]]*)\],?\s*\);/.exec(text.slice(at));
  assert.ok(effectStart > 0 && deps !== null, "the probeEnd cleanup is an effect with a dependency list");
  assert.ok(!/\bmachines\b/.test(deps[1]), `the cleanup depends on [${deps[1]}]: \`machines\` is a new object on every render`);
});

const hook = (name: string) => readFileSync(path.join(SRC, "hooks", name), "utf8");

test("no hook of the Machine pane calls a session command that draws while rendering", () => {
  // `io.send` and `machines.withSession` bump and sync: only reads (getSession) may run in a render.
  const change = hook("useToolChangeSetup.ts");
  assert.ok(/machines\.changeView\(/.test(change), "the facts are a pure read");
  assert.ok(/machines\.changeResolve\(/.test(change), "the session's check is a pure read");
  assert.ok(!/machine_change_(view|resolve)_json/.test(change), "neither goes through io.send");
  const workbenches = hook("useWorkbenches.ts");
  assert.ok(/changeView: \(id: string\) => getSession\(\)\?\./.test(workbenches), "changeView does not sync");
  assert.ok(/changeResolve: \(id: string, draft: string\) => getSession\(\)\?\./.test(workbenches), "changeResolve does not sync");
});

test("the tell callbacks of the test run and calibrate steps do not depend on the `machines` object", () => {
  for (const name of ["useTestRun.ts", "useCalibrate.ts"]) {
    const text = hook(name);
    const at = text.indexOf("const tell = useCallback(");
    assert.ok(at > 0, `${name} has tell`);
    const deps = /\},\s*\[([^\]]*)\],?\s*\);/.exec(text.slice(at));
    assert.ok(deps !== null && !/\bmachines\b/.test(deps[1]), `${name}: tell depends on [${deps?.[1]}]`);
  }
});
