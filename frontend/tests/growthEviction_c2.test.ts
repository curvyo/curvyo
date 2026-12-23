// `specs/yccg-cloud` c2 fault 1 d: a write that grows the store runs the eviction within the cap;
// one run at a time, growth during a run gives one more run, a write that does not grow none.
import assert from "node:assert/strict";
import { test } from "node:test";

import { GrowthEviction } from "../src/lib/growthEviction.ts";

test("growth runs the eviction once at a time, a shrink or the same size not at all", async () => {
  let runs = 0;
  let release: () => void = () => undefined;
  const eviction = new GrowthEviction(
    () =>
      new Promise<void>((resolve) => {
        runs += 1;
        release = resolve;
      }),
  );
  eviction.grew(10, 10);
  eviction.grew(10, 5);
  assert.equal(runs, 0);
  eviction.grew(0, 100);
  assert.equal(runs, 1);
  eviction.grew(100, 200);
  eviction.grew(200, 300);
  assert.equal(runs, 1, "growth during a run waits for it");
  release();
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(runs, 2, "one more run for all the growth during the first");
  release();
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(runs, 2);
  eviction.grew(0, 1);
  assert.equal(runs, 3, "idle again: the next growth runs at once");
});
