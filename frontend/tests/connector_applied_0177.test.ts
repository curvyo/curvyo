import { test } from "node:test";
import assert from "node:assert/strict";

import { announceApplied, followApplies } from "../src/lib/connectorApplied.ts";

test("an apply makes the other forms of the same connector read again", () => {
  const read: string[] = [];
  const own = () => void read.push("own");
  const stopOwn = followApplies("this", own);
  const stopOther = followApplies("this", () => void read.push("other"));
  const stopForeign = followApplies("shop:7447", () => void read.push("foreign"));
  announceApplied("this", own);
  assert.deepEqual(read, ["other"]);
  stopOther();
  announceApplied("this", own);
  assert.deepEqual(read, ["other"]);
  stopOwn();
  stopForeign();
});
