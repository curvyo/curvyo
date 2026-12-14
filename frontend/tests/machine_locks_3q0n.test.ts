import assert from "node:assert/strict";
import { test } from "node:test";

import type { LinkEntry } from "../src/lib/connectorLink.ts";
import {
  type SettingGroup,
  type SettingRow,
  type SettingsView,
  decodeSettingsView,
  footerText,
  groupCount,
  linkJson,
  revertName,
} from "../src/lib/machineSettingsView.ts";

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

function group(rows: number, locked: number, changed: number): SettingGroup {
  return { name: "Motion", rows: Array.from({ length: rows }, () => row({})), changed, locked };
}

test("S2-C11: the group heading counts rows, locked and changed in that order", () => {
  assert.equal(groupCount(group(6, 0, 0)), "6");
  assert.equal(groupCount(group(6, 0, 2)), "6 · 2 changed");
  assert.equal(groupCount(group(6, 6, 0)), "6 · 6 locked");
  assert.equal(groupCount(group(8, 3, 1)), "8 · 3 locked · 1 changed");
});

test("S2-C11: the footer adds the locked count before the changed count", () => {
  const view = {
    footer: { read_at_ms: new Date(2026, 11, 13, 14, 5).getTime(), answered: 74, changed: 1, locked: 12 },
    bar: { read: { enabled: true, cause: null, busy: false } },
  } as unknown as SettingsView;
  assert.equal(footerText(view, null), "Read at 14:05 · 74 settings · 12 locked · 1 changed");
});

test("S2-C11: a locked row's revert only drops the pending change", () => {
  assert.equal(revertName(row({ changed: true, was: "8000.000" })), "Revert X max rate to 8,000.000 mm/min");
  assert.equal(revertName(row({ changed: true, locked: true })), "Drop the change of X max rate");
});

test("S2-C11: the session's lock line and the connector's name travel through the view and the link", () => {
  const text = JSON.stringify({
    not_read: false,
    member: false,
    groups: [],
    bar: {},
    footer: {},
    failure: null,
    lock_line: "12 locked at the connector workshop-pi · curvyoctl settings unlock",
  });
  assert.equal(decodeSettingsView(text)?.lock_line, "12 locked at the connector workshop-pi · curvyoctl settings unlock");
  const entry = {
    link: "paired",
    readError: null,
    lost: false,
    status: null,
    session: { role: "Owner", name: "Marc" },
    paired: { connectorName: "workshop-pi", fingerprint: "x" },
    controller: { name: "GRBL", firmware: "1.1f", dialect: "gcode" },
  } as unknown as LinkEntry;
  assert.equal(JSON.parse(linkJson(entry, true)).connector, "workshop-pi");
});
