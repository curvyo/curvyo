// `specs/3q0n-machine-setup-and-jog` slice 6 (S6-C8): the connector's own jog device in the Jog tab is
// read only and follows the connector's status; no Arm toggle, no outline, no success notice.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

import type { StatusMessage } from "../src/lib/connectorText.ts";
import { HOOK_FOOTER, HOOK_NAME, hookAnnouncement, hookArmed, hookLine } from "../src/lib/jogHook.ts";

const SRC = path.resolve(import.meta.dirname, "..", "src");
const source = (rel: string) => readFileSync(path.join(SRC, rel), "utf8");

function status(extra: Partial<StatusMessage> = {}): StatusMessage {
  return { type: "Status", state: { name: "Idle" }, job: null, position: null, alarm: null, ...extra } as StatusMessage;
}

test("S6-C8: the row follows the connector's status and only a paired connection says anything", () => {
  assert.equal(hookArmed(status({ hook_armed: true }), true), true);
  assert.equal(hookArmed(status(), true), false);
  assert.equal(hookArmed(status({ hook_armed: true }), false), false);
  assert.equal(hookArmed(null, true), false);
});

test("S6-C8: the row's words are the UX notes'", () => {
  assert.equal(HOOK_NAME, "Jog device at the connector");
  assert.equal(HOOK_FOOTER, "Armed (hook)");
  assert.equal(hookLine("workshop-pi"), "Armed (hook) at workshop-pi");
  assert.equal(hookLine(""), "Armed (hook)");
  assert.equal(hookAnnouncement(true), "The connector's jog device is armed");
  assert.equal(hookAnnouncement(false), "The connector's jog device is disarmed");
});

test("S6-C8: the hook row has no button and no outline; the footer names it", () => {
  const devices = source("components/machinePane/DevicesSection.tsx");
  const row = devices.slice(devices.indexOf("function HookRow"), devices.indexOf("interface Props"));
  assert.ok(row.includes('data-device="hook"'));
  assert.ok(!/<button|aria-pressed|onClick/.test(row), "arming happens at the connector");
  const tab = source("components/machinePane/JogTab.tsx");
  assert.ok(tab.includes("HOOK_FOOTER") && tab.includes("data-armed-hook-footer"));
  // The Move outline marks the app's own devices only (D22).
  assert.ok(tab.includes("devices.anyArmed ? \"border-[var(--armed-accent)]\""));
  assert.ok(!tab.includes("hook !== null ? \"border"));
});
