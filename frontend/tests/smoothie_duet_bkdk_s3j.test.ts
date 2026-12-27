// `specs/bkdk-canonical-machine-interface` slice 3, step Q7 (S3j-C14; UX 8.3, 8.4, 8.6): the controls
// Smoothieware and Duet do not take yet, their words, Smoothieware as a machine that cannot home,
// the pause at a tool change that Resume continues, and the machine pane's Settings-only rule.
import assert from "node:assert/strict";
import { test } from "node:test";

import { type LinkHost, type LinkEntry, createLinkStore } from "../src/lib/connectorLink.ts";
import { type ListEntry } from "../src/lib/jobList.ts";
import { type ControllerInfo, type JobState, type StatusMessage } from "../src/lib/connectorText.ts";
import { frameCause } from "../src/lib/frameControls.ts";
import { cannotHome, continueCause, homeButton, machineStep, inToolChange, jogCause, notForController, startResumeCause, toolChangeLine, withoutMotion } from "../src/lib/machineControls.ts";
import { unlockCause } from "../src/lib/machineJogView.ts";
import { linkJson } from "../src/lib/machineSettingsView.ts";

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
const entry = (name: string, keys: string[] | undefined, s: StatusMessage | null = status({ name: "Idle" })): LinkEntry => ({
  ...createLinkStore(host()).get("x"),
  link: "paired",
  status: s,
  controller: { name, firmware: "", ...(keys === undefined ? {} : { dialect_keys: keys }) } as ControllerInfo,
});

const SMOOTHIE = (s?: StatusMessage | null) => entry("Smoothieware", ["mill-smoothie"], s);
const DUET = (s?: StatusMessage | null) => entry("Duet", ["mill-duet"], s);

test("s3j_c14 Home, Jog, Frame and Unlock are greyed with the controller's name", () => {
  for (const [e, word] of [
    [SMOOTHIE(), "Smoothieware"],
    [DUET(), "Duet"],
  ] as const) {
    const cause = `Not for ${word} yet`;
    assert.deepEqual(homeButton(e), { enabled: false, busy: false, cause });
    assert.equal(jogCause(e, false), cause);
    assert.equal(frameCause(e, null), cause);
    assert.equal(unlockCause(e, null), cause);
    assert.equal(notForController(e), cause);
  }
});

test("s3j_c14 the name from the keys first, from the controller's name only without keys", () => {
  assert.equal(withoutMotion(entry("Anything", ["mill-smoothie"])), "Smoothieware");
  assert.equal(withoutMotion(entry("Smoothieware", undefined)), "Smoothieware");
  assert.equal(withoutMotion(entry("Duet", undefined)), "Duet");
  assert.equal(withoutMotion(entry("LinuxCNC", [])), "LinuxCNC");
  // GRBL keys on a connector named like another controller: the keys win.
  assert.equal(withoutMotion(entry("Duet", ["mill-grbl"])), null);
  assert.equal(notForController(entry("Grbl", ["mill-grbl", "laser-grbl"])), null);
  assert.equal(homeButton(entry("Grbl", ["mill-grbl"])).enabled, true);
});

test("s3j_c14 Smoothieware cannot home, the Duet can", () => {
  assert.equal(cannotHome(SMOOTHIE()), true);
  assert.equal(cannotHome(DUET()), false);
  assert.equal(cannotHome(entry("Grbl", ["mill-grbl"])), false);
});

test("s3j_c14 Resume at a tool change is enabled and the line names the change", () => {
  const held = status({ name: "Paused" }, { tool_change: "Tool change: T2 Flat 3.175 mm", job: { job_id: JOB, line: 40, lines: 412, elapsed_ms: 5000 } });
  for (const e of [SMOOTHIE(held), DUET(held)]) {
    assert.equal(inToolChange(e.status), true);
    assert.equal(startResumeCause(e), null);
    assert.equal(toolChangeLine(e.status), "Paused at line 41: Tool change: T2 Flat 3.175 mm");
  }
});

test("s3j_c14 the machine pane builds Settings only for LinuxCNC, Smoothieware and Duet", () => {
  const flag = (e: LinkEntry) => JSON.parse(linkJson(e, true)).settings_only;
  assert.equal(flag(SMOOTHIE()), true);
  assert.equal(flag(DUET()), true);
  assert.equal(flag(entry("LinuxCNC", ["mill-linuxcnc"])), true);
  assert.equal(flag(entry("Grbl", ["mill-grbl"])), undefined);
});

test("s3j_c14 a Duet that is not homed opens the Machine step with its own cause, as the plain cause does (UX 8.6)", () => {
  const row = (cause: string): ListEntry => ({ job_id: "box", name: "box.g", lines: 40, interrupted_at: 9, restart_line: 8, restart_cause: cause }) as ListEntry;
  for (const cause of ["Not homed", "Duet is not homed"]) {
    assert.equal(machineStep(DUET(), row(cause), true), "Not homed", cause);
    assert.equal(continueCause(DUET(), row(cause), true), null, cause);
  }
  // the name must be the controller's own
  assert.equal(machineStep(DUET(), row("LinuxCNC is not homed"), true), null);
  assert.equal(continueCause(DUET(), row("LinuxCNC is not homed"), true), "LinuxCNC is not homed");
});

test("slice 4 fix 2 (UX 9.6): an interrupted laser row of a Smoothieware connector greys Continue job by its own cause", () => {
  const row = { job_id: "sign", name: "sign.gcode", lines: 6, interrupted_at: 5, restart_line: 4, restart_cause: "Not for laser jobs yet" } as ListEntry;
  assert.equal(continueCause(entry("Smoothieware", ["mill-smoothie", "laser-smoothie"]), row, false), "Not for laser jobs yet");
});
