// `specs/3q0n-machine-setup-and-jog` slice 4c (S4c-C15): the Points section of the Jog tab as far
// as the shell decides it: the three row kinds, the active mark, the inline delete of an own
// point, the locked row, the fold, the greyed causes and the words. The rules (legs, travel,
// locks, bytes) are Rust's and tested there; nothing here waits.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { type LinkEntry, type LinkHost, createLinkStore } from "../src/lib/connectorLink.ts";
import { type StatusMessage } from "../src/lib/connectorText.ts";
import {
  type PointsView,
  addCause,
  addDefaults,
  coordText,
  coordsText,
  decodeGo,
  decodePoints,
  foldLabel,
  foldRows,
  goFailure,
  parseMm,
  pointCause,
  readLabel,
  writeFailure,
} from "../src/lib/machinePointsView.ts";

const source = (file: string) => readFileSync(new URL(`../src/${file}`, import.meta.url), "utf8");
const host = (): LinkHost => ({ invoke: () => Promise.resolve(undefined as never), listen: () => Promise.resolve(() => undefined) });
const status = (name: string): StatusMessage => ({ type: "Status", state: { name }, job: null, position: null, alarm: null }) as StatusMessage;
const entry = (name: string): LinkEntry => ({ ...createLinkStore(host()).get("x"), link: "paired", status: status(name) });

const row = (key: string, extra: Record<string, unknown> = {}) => ({
  key,
  group: "zero",
  name: `Work zero ${Number(key.slice(2)) - 3}`,
  coords: [-100, -50.5, -20],
  answered: true,
  active: false,
  unset: false,
  lock: null,
  ...extra,
});

const VIEW: PointsView = {
  available: true,
  z: true,
  mill: true,
  read: true,
  read_at_ms: 0,
  homing_off: false,
  home_first: false,
  active_lock: null,
  rows: [
    row("G54", { active: true }) as never,
    row("G55", { lock: "Locked at the connector by Marc on 13 Dec 2026" }) as never,
    row("G56", { unset: true, coords: [0, 0, 0] }) as never,
    row("G57", { unset: true, coords: [0, 0, 0] }) as never,
    row("G58", { unset: true, coords: [0, 0, 0] }) as never,
    row("G28", { group: "stored", name: "Park position" }) as never,
  ],
  own: [{ index: 0, name: "Sensor", coords: [-30, -40, -25] }],
  own_full: false,
  go_cause: null,
};

test("S4c-C15: the section draws the three row kinds as groups of one grid named Points", () => {
  const section = source("components/machinePane/PointsSection.tsx");
  assert.match(section, /role="grid" aria-label="Points"/);
  for (const group of ["Work zeros", "Controller positions", "Own points"]) assert.match(section, new RegExp(`aria-label="${group}"`));
  assert.match(source("components/machinePane/JogTab.tsx"), /<PointsSection/);
  assert.match(section, /offsets in machine coordinates/);
});

test("S4c-C15: the active work zero is a checked radio and Make active names the system", () => {
  const section = source("components/machinePane/PointsSection.tsx");
  assert.match(section, /role="radio"/);
  assert.match(section, /aria-checked=\{row\.active\}/);
  assert.match(section, /Make \$\{row\.name\} \$\{row\.key\} active/);
  assert.match(section, /sendSet\(row\.key, \{ do: "activate" \}\)/);
  assert.equal(VIEW.rows.filter((r) => r.active).length, 1);
  // Manual activation: moving the focus never sends.
  assert.doesNotMatch(section, /onFocus=\{[^}]*activate/);
});

test("S4c-C15: an own point is deleted by the inline confirm: trash, soft red row, press again", () => {
  const section = source("components/machinePane/PointsSection.tsx");
  assert.match(section, /useDeleteArm\(\)/);
  assert.match(section, /arm\.press\(id, `Press again to delete \$\{own\.name\}`/);
  assert.match(section, /kind: "delete"/);
  const rows = source("components/machinePane/PointRow.tsx");
  assert.match(rows, /bg-\[var\(--destructive-soft\)\]/);
  assert.match(rows, /ARM_TRASH/);
  assert.match(rows, /Press again to delete/);
  // Deleting sends nothing to the controller: it is a session call, no invoke.
  assert.doesNotMatch(section, /invoke\(/);
});

test("S4c-C15: a locked row shows the lock instead of Set and Go to stays", () => {
  const section = source("components/machinePane/PointsSection.tsx");
  assert.match(section, /<LockGlyph words=\{row\.lock/);
  const locked = VIEW.rows.find((r) => r.key === "G55");
  assert.equal(locked?.lock, "Locked at the connector by Marc on 13 Dec 2026");
  // Go to is not a write: its cause ignores the lock.
  assert.equal(pointCause(entry("Idle"), VIEW, "go", { going: null, answered: true, stored: false }), null);
  assert.match(source("components/machinePane/PointRow.tsx"), /role="img" aria-label=\{words\}/);
});

test("S4c-C1: an unanswered row shows a dash and its Go to is greyed Not read", () => {
  assert.equal(coordsText([null, null, null], true), "X \u2014 Y \u2014 Z \u2014");
  assert.equal(pointCause(entry("Idle"), VIEW, "go", { going: null, answered: false, stored: false }), "Not read");
  assert.equal(coordText(-42.15), "\u221242.150");
  assert.equal(coordsText([40, 60, -42.15], true), "X 40.000 Y 60.000 Z \u221242.150");
  assert.equal(coordsText([40, 60, -42.15], false), "X 40.000 Y 60.000");
});

test("S4c-C4: work zeros that are zero and not active fold into one row, adjacent ones as a range", () => {
  const { shown, folded, label } = foldRows(VIEW.rows);
  assert.deepEqual(shown.map((r) => r.key), ["G54", "G55"]);
  assert.deepEqual(folded.map((r) => r.key), ["G56", "G57", "G58"]);
  assert.equal(label, "G56 to G58 \u00b7 not set");
  assert.equal(foldLabel([55, 57, 58, 59]), "G55, G57 to G59 \u00b7 not set");
  assert.equal(foldLabel([]), "");
});

test("S4c-C2: reading is on the opening, Set and the press of Read only, never polled", () => {
  const hook = source("hooks/useMachinePoints.ts");
  assert.match(hook, /opened\.current/);
  assert.doesNotMatch(hook, /setInterval\([^)]*read/);
  assert.match(hook, /name !== "Idle" && name !== "Ready" && name !== "Done" && name !== "Alarm"/);
  // The interval that exists is the path's keep-alive.
  assert.match(hook, /jogRef\.current\.keep\(\)/);
  // The keep-alive restarts only with a new Go to, never with a render.
  assert.match(hook, /\}, \[going, finish\]\);/);
  assert.equal(pointCause(entry("Running"), VIEW, "read", { going: null, answered: true, stored: false }), "A job is running");
});

test("S4c-C7, C12: Go to is greyed with Home first, Set a Change height first or Going to", () => {
  const home = { ...VIEW, home_first: true };
  assert.equal(pointCause(entry("Idle"), home, "go", { going: null, answered: true, stored: false }), "Home first");
  assert.equal(pointCause(entry("Idle"), home, "set", { going: null, answered: true, stored: true }), "Home first");
  // Work zeros and Make active need no homing.
  assert.equal(pointCause(entry("Idle"), home, "set", { going: null, answered: true, stored: false }), null);
  assert.equal(pointCause(entry("Idle"), home, "make-active", { going: null, answered: true, stored: false }), null);
  const none = { ...VIEW, go_cause: "Set a Change height first" };
  assert.equal(pointCause(entry("Idle"), none, "go", { going: null, answered: true, stored: false }), "Set a Change height first");
  assert.equal(pointCause(entry("Jogging"), VIEW, "set", { going: "Sensor", answered: true, stored: false }), "Going to Sensor");
});

test("S4c-C8: Lower Z takes the Go to cell after a Go to on a mill, guarded 400 ms, never on a laser", () => {
  const section = source("components/machinePane/PointsSection.tsx");
  assert.match(section, /view\.mill && hasZ && points\.arrived/);
  assert.match(section, /Lower Z at \$\{name\}/);
  const hook = source("hooks/useMachinePoints.ts");
  assert.match(hook, /ARM_GUARD_MS/);
  assert.match(hook, /!ended\.lowering && t !== null && t\.hasZ/);
});

test("S4c-C10, C11: a refusal of the session or the connector is one failure line, nothing sent", () => {
  assert.equal(decodeGo('{"legs":null,"z_up":false,"error":"Outside the travel."}').error, "Outside the travel.");
  assert.equal(decodeGo("garbage").legs, null);
  assert.equal(goFailure("Sensor", "Outside the travel."), "Go to Sensor stopped: Outside the travel.");
  assert.equal(writeFailure("G55", { result: "locked" }), "G55 locked, not written.");
  assert.equal(writeFailure("G55", { result: "written" }), null);
  const hook = source("hooks/useMachinePoints.ts");
  assert.match(hook, /answer\.legs === null/);
  assert.match(hook, /connector_path_hold/);
});

test("S4c-C13: Add point greys its tick with Needs a name or Needs X and Y and sends nothing to the controller", () => {
  assert.equal(addCause("", "1", "2"), "Needs a name");
  assert.equal(addCause("A", "", "2"), "Needs X and Y");
  assert.equal(addCause("A", "1", "x"), "Needs X and Y");
  assert.equal(addCause("A", "1.5", "-2"), null);
  assert.equal(parseMm("\u22123.5"), -3.5);
  assert.equal(parseMm("1e3"), null);
  assert.deepEqual(addDefaults(3, [-1, -2, -3]), { name: "Point 4", x: "-1.000", y: "-2.000", z: "-3.000" });
  assert.deepEqual(addDefaults(0, null), { name: "Point 1", x: "", y: "", z: "" });
  const rows = source("components/machinePane/PointRow.tsx");
  assert.doesNotMatch(rows, /invoke\(/);
});

test("S4c-C12: homing off says so once under the heading; no success notice is drawn", () => {
  const section = source("components/machinePane/PointsSection.tsx");
  assert.match(section, /view\.homing_off/);
  assert.match(source("lib/machinePointsView.ts"), /Homing is off: points are measured from where the machine was switched on/);
  assert.doesNotMatch(section, /toast|Notice|notice\(/);
  assert.equal(readLabel({ ...VIEW, read: false }, () => "x"), "Not read");
  assert.equal(readLabel(VIEW, () => "14:05"), "Read at 14:05");
});

test("S4c-C14: the session view decodes only for an owner's available list", () => {
  assert.equal(decodePoints('{"available":false}'), null);
  assert.equal(decodePoints("nonsense"), null);
  assert.equal(decodePoints(JSON.stringify(VIEW))?.rows.length, 6);
});
