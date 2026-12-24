// `specs/bkdk-canonical-machine-interface` slice 1 step 6 (S1-C27, S1-C31, S1-C42; UX 1.4): the
// job block's words while LinuxCNC's `M6` waits, Resume's cause there, Start's cause with the
// machine off, and the controls LinuxCNC does not take yet.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type LinkHost, type LinkEntry, createLinkStore } from "../src/lib/connectorLink.ts";
import { type ControllerInfo, type JobState, type StatusMessage, jobStateLine } from "../src/lib/connectorText.ts";
import { frameCause } from "../src/lib/frameControls.ts";
import { homeButton, jogCause, startResumeCause } from "../src/lib/machineControls.ts";

const JOB = "11111111-1111-4111-8111-111111111111";
const status = (state: JobState, extra: Partial<StatusMessage> = {}): StatusMessage => ({
  type: "Status",
  state,
  job: null,
  position: null,
  alarm: null,
  ...extra,
});
const host = (): LinkHost => ({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => undefined) });
const info = (name: string): ControllerInfo => ({ name, firmware: "" });
const entry = (s: StatusMessage | null, name = "LinuxCNC"): LinkEntry => ({
  ...createLinkStore(host()).get("x"),
  link: "paired",
  status: s,
  controller: info(name),
});

test("s1_c31 the wait at an M6 reads as Paused at the line with the controller's tool change", () => {
  const waiting = status({ name: "Paused" }, { wait: "tool_change", job: { job_id: JOB, line: 1481, lines: 2000, elapsed_ms: 5000 } });
  assert.equal(jobStateLine(waiting, null)?.text, "Paused at line 1,482: Waiting for the tool change at the controller");
  const plain = status({ name: "Paused" }, { job: { job_id: JOB, line: 1481, lines: 2000, elapsed_ms: 5000 } });
  assert.equal(jobStateLine(plain, null)?.text, "Paused");
});

test("s1_c31 Resume is greyed with its cause during the wait and not otherwise", () => {
  const waiting = status({ name: "Paused" }, { wait: "tool_change" });
  assert.equal(startResumeCause(entry(waiting)), "Confirm the tool change at the controller");
  assert.equal(startResumeCause(entry(status({ name: "Paused" }))), null);
});

test("s1_c42 Start is greyed with the controller's word when LinuxCNC is off or in E-stop", () => {
  for (const word of ["Machine off", "E-stop"]) {
    const off = status({ name: "Ready" }, { detail: `Controller state: ${word}` });
    assert.equal(startResumeCause(entry(off)), `Controller state: ${word}`);
  }
  assert.equal(startResumeCause(entry(status({ name: "Ready" }))), null);
});

test("s1_c27 Home, Jog and Frame are greyed 'Not for LinuxCNC yet' on LinuxCNC only", () => {
  const idle = status({ name: "Idle" });
  assert.deepEqual(homeButton(entry(idle)), { enabled: false, busy: false, cause: "Not for LinuxCNC yet" });
  assert.equal(jogCause(entry(idle), false), "Not for LinuxCNC yet");
  assert.equal(frameCause(entry(idle), null), "Not for LinuxCNC yet");
  assert.equal(homeButton(entry(idle, "Grbl")).enabled, true);
  assert.equal(jogCause(entry(idle, "Grbl"), false), null);
});
