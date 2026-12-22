// crx6 criterion 19, the dev start: what the dev script does with port 1420.

import assert from "node:assert/strict";
import { test } from "node:test";

import { planDev } from "../scripts/tauriDevPlan.mjs";

test("a free port starts Vite", () => {
  assert.equal(planDev("free", 1420).action, "start");
});

test("this project's Vite on the port is reused, not started twice", () => {
  const plan = planDev("ours", 1420);
  assert.equal(plan.action, "reuse");
  assert.match(plan.line, /reusing/);
});

test("a foreign listener fails and names the port", () => {
  const plan = planDev("foreign", 1420);
  assert.equal(plan.action, "fail");
  assert.match(plan.line, /port 1420/);
});
