import assert from "node:assert/strict";
import { test } from "node:test";

import type { LinkEntry } from "../src/lib/connectorLink.ts";
import {
  type SettingRow,
  type SettingsView,
  changedText,
  clockText,
  decodeSettingsView,
  fileName,
  footerText,
  groupedValue,
  linkCause,
  linkJson,
  maskWords,
  plainText,
  readFailure,
  writeFailure,
} from "../src/lib/machineSettingsView.ts";
import {
  MACHINE_PANE_KEY,
  closeMachinePane,
  machinePaneState,
  openMachinePane,
  rememberTab,
  rememberedTab,
  toggleMachinePane,
} from "../src/lib/machinePaneStore.ts";

function entry(patch: Partial<LinkEntry>): LinkEntry {
  return {
    link: "paired",
    readError: null,
    lost: false,
    status: null,
    session: { role: "Owner", name: "Marc" },
    controller: { name: "GRBL", firmware: "1.1f", dialect: "gcode" },
    ...patch,
  } as LinkEntry;
}

function row(patch: Partial<SettingRow>): SettingRow {
  return {
    key: "$110",
    name: "X max rate",
    kind: "number",
    value: "20040.000",
    unit: "mm/min",
    was: null,
    changed: false,
    invalid: false,
    unknown: false,
    editable: true,
    axes: 3,
    locked: false,
    lock: null,
    note: null,
    ...patch,
  };
}

test("S1-C8: the link's cause is in words, the browser has none to ask", () => {
  assert.equal(linkCause(entry({}), true), null);
  assert.equal(linkCause(entry({ link: "not_paired" }), true), "Not paired");
  assert.equal(linkCause(entry({ lost: true }), true), "Connection lost");
  assert.equal(linkCause(entry({ controller: null }), true), "No controller found");
  assert.equal(
    linkCause(entry({ controller: { name: "HPGL", firmware: "", dialect: "hpgl" } as LinkEntry["controller"] }), true),
    "Not available for this controller",
  );
  assert.equal(linkCause(entry({}), false), "Not available in the browser");
});

test("S1-C13: the session is told the role, the state and the cause", () => {
  const owner = JSON.parse(linkJson(entry({ status: { state: { name: "Running" } } as LinkEntry["status"] }), true));
  assert.deepEqual(owner, { cause: null, state: "Running", owner: true, connector: null });
  const member = JSON.parse(linkJson(entry({ session: { role: "Member" } as LinkEntry["session"] }), true));
  assert.equal(member.owner, false);
  const unknown = JSON.parse(linkJson(entry({ session: null }), true));
  assert.equal(unknown.owner, true, "an unknown role keeps the owner's layout, greyed by its cause");
});

test("S1-C10: the failure lines name the cause, a good answer has none", () => {
  assert.equal(readFailure({ kind: "read", settings: {} }), null);
  assert.equal(
    readFailure({ kind: "refused", message: "Settings are not read now: A job is running." }),
    "Read failed: A job is running.",
  );
  assert.equal(writeFailure({ kind: "written", results: [], table: {} }), null);
  assert.equal(writeFailure({ kind: "ownerRequired", message: "" }), "Only an owner changes machine settings.");
  assert.equal(
    writeFailure({ kind: "refused", message: "Settings are not written now: The machine is in Alarm." }),
    "Write failed: The machine is in Alarm.",
  );
});

test("the table's words: grouped numbers, changed text, switch and mask words", () => {
  assert.equal(groupedValue("20040.000"), "20,040.000");
  assert.equal(groupedValue("-1250"), "-1,250");
  assert.equal(groupedValue("Ortur Wi-Fi"), "Ortur Wi-Fi");
  assert.equal(changedText(row({ was: "8000.000", changed: true })), "Changed, was 8,000.000 mm/min");
  assert.equal(changedText(row({ was: null, changed: true })), "Changed, was not listed");
  assert.equal(maskWords(row({ kind: "mask", value: "5" })), "Inverted: X, Z");
  assert.equal(maskWords(row({ kind: "mask", value: "0" })), "Inverted: none");
  assert.equal(plainText(row({ kind: "switch", value: "1", unit: "" })), "On");
  assert.equal(plainText(row({ unknown: true, value: "" })), "Unknown");
  assert.equal(plainText(row({ kind: "text", value: "Ortur Wi-Fi", unit: "" })), "Ortur Wi-Fi");
  assert.equal(fileName("Generic GRBL router copy"), "Generic GRBL router copy settings.txt");
  assert.equal(fileName("a/b:c"), "a b c settings.txt");
});

test("the footer says the plain state, the table's own time and the count of changed rows", () => {
  const view = decodeSettingsView(
    JSON.stringify({
      not_read: false,
      member: false,
      groups: [],
      bar: {
        read: { enabled: true, cause: null, busy: false },
        write: null,
        write_count: 0,
        load: true,
        save: { enabled: true, cause: null, busy: false },
      },
      footer: { read_at_ms: new Date(2026, 11, 13, 14, 5).getTime(), answered: 74, changed: 2, locked: 0 },
      failure: null,
    }),
  ) as SettingsView;
  assert.equal(footerText(view, null), "Read at 14:05 · 74 settings · 2 changed");
  assert.equal(clockText(new Date(2026, 11, 13, 9, 3).getTime()), "09:03");
  const unread = { ...view, footer: { read_at_ms: null, answered: 0, changed: 0, locked: 0 } };
  assert.equal(footerText(unread, null), "Not read");
  assert.equal(decodeSettingsView("null"), null);
  assert.equal(decodeSettingsView("nonsense"), null);
});

test("S1-C1: the pane opens for one profile at a time, a press on the same toggle closes it", () => {
  closeMachinePane();
  openMachinePane("a", true);
  assert.deepEqual(
    { profileId: machinePaneState().profileId, byKey: machinePaneState().byKey, tab: machinePaneState().tab },
    { profileId: "a", byKey: true, tab: null },
  );
  toggleMachinePane("b", false);
  assert.equal(machinePaneState().profileId, "b", "another profile's press switches the pane");
  toggleMachinePane("b", false);
  assert.equal(machinePaneState().profileId, null);
});

test("S1b-C1: the last tab is remembered on this computer and nothing usable is null", () => {
  const kept = new Map<string, string>();
  const storage = {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => void kept.set(key, value),
  };
  assert.equal(rememberedTab(storage), null);
  rememberTab("settings", storage);
  assert.equal(kept.get(MACHINE_PANE_KEY), '{"tab":"settings"}');
  assert.equal(rememberedTab(storage), "settings");
  rememberTab("setup", storage);
  assert.equal(rememberedTab(storage), "setup");
  rememberTab("jog", storage);
  assert.equal(rememberedTab(storage), "jog", "the Jog tab is remembered from slice 4 on");
  kept.set(MACHINE_PANE_KEY, '{"tab":"sensors"}');
  assert.equal(rememberedTab(storage), null, "a tab that is not built is not remembered");
  kept.set(MACHINE_PANE_KEY, "nonsense");
  assert.equal(rememberedTab(storage), null);
  const refusing = {
    getItem: () => {
      throw new Error("blocked");
    },
    setItem: () => {
      throw new Error("blocked");
    },
  };
  assert.equal(rememberedTab(refusing), null);
  rememberTab("settings", refusing);
});
