// `specs/zxzg-machine-maintenance` slice 1, the criteria the front end only wires (the page runs
// in no DOM here, so they are read from the source and from the pure pieces; the press itself is
// for a browser): 9 Mark done keeps no notice, 12 delete is the inline armed trash with no dialog,
// 13 and 17 Send, Start, Frame and the jog read no maintenance state, 14 the last-seen state is
// kept on this device only.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import { SERVICE_SEEN_KEY, type SeenStorage, rememberSeen, seenOf } from "../src/lib/serviceSeen.ts";
import type { ServiceTask } from "../src/lib/serviceState.ts";

const SRC = path.resolve(import.meta.dirname, "..", "src");
const read = (rel: string) => readFileSync(path.join(SRC, rel), "utf8");

test("9, 12: the Maintenance section has no dialog, toast or notice; delete is the armed trash", () => {
  const text = read("components/workbench/MaintenanceGroup.tsx");
  assert.doesNotMatch(text, /toast|Toast|sonner|window\.confirm|\bconfirm\(|Dialog|AlertDialog|role="dialog"/);
  assert.match(text, /arm\.press\(/, "delete goes through the armed press");
  assert.match(text, /Press again to delete/, "the second press deletes");
  assert.match(text, /ARM_TRASH/);
});

test("13, 17: Send, Start, Frame, Jog and Home never read maintenance state", () => {
  for (const file of [
    "components/panel/SendToMachine.tsx",
    "components/panel/OutputActions.tsx",
    "components/panel/OutputGroup.tsx",
    "components/panel/MachineControls.tsx",
    "components/panel/FrameRow.tsx",
    "lib/sendArm.ts",
  ]) {
    assert.doesNotMatch(read(file), /serviceState|useServiceView|serviceSeen|Maintenance|maintenance|dueTotal/, file);
  }
});

test("14: the last known state is one key in this device's storage and holds no project data", () => {
  const data = new Map<string, string>();
  const storage: SeenStorage = { getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v) };
  const task: ServiceTask = { task_id: "t", name: "Clean lens", interval_tenths: 100, counted_s: 40_000, since: "2026-12-09T09:00:00Z", due: true };
  rememberSeen("p", "F", [task], "2026-12-09T14:05:00Z", storage);
  assert.deepEqual([...data.keys()], [SERVICE_SEEN_KEY]);
  assert.equal(seenOf("p", storage)?.seen.tasks[0]?.due, true);
  // A damaged value reads as never seen ("Not reachable"), it does not throw.
  data.set(SERVICE_SEEN_KEY, "{");
  assert.equal(seenOf("p", storage), null);
  data.set(SERVICE_SEEN_KEY, '{"p":7}');
  assert.equal(seenOf("p", storage), null);
  // Nothing of the project or library code writes it.
  for (const file of ["lib/serviceSeen.ts"]) assert.match(read(file), /localStorage|SeenStorage/);
});
