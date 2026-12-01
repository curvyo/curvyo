// Every number of an operation's settings (laser Power, Speed, Passes; plotter Pressure, Speed,
// Passes; the stitch numbers; CNC Depth, Feed, Plunge) is the panel's Value field with its bar
// (customer 2026-11-29, Frage 438 A): one component, the session's chip text, Up/Down steps, a
// drag is one commit.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { familyTrack, laserTrack, trackBar, trackStepped, trackText, trackValueAt } from "../src/lib/settingsTrack.ts";

const source = (path: string) => readFileSync(new URL(`../src/components/panel/${path}`, import.meta.url), "utf8");

test("the laser and family settings draw their numbers with one Value field adapter", () => {
  const family = source("FamilyBody.tsx");
  assert.match(family, /<SettingsValueField\b/);
  assert.doesNotMatch(family, /<EntryField\b|<SettingsNumberField\b/, "no field of its own");
  const laser = source("SettingsNumberFields.tsx");
  assert.match(laser, /export function SettingsValueField\(/);
  assert.match(laser, /<ValueField\b/);
  assert.match(laser, /<SettingsValueField\b/, "the laser's Power, Speed and Passes use it too");
  assert.match(laser, /messages=\{CHIP_IS_MESSAGE\}/, "the session's validation message stays the message");
  assert.doesNotMatch(laser, /<EntryField\b/);
});

test("a drag snaps to the field's grid within its bar", () => {
  const power = laserTrack("power", 6000);
  assert.equal(trackValueAt(power, 0, "normal"), 1);
  assert.equal(trackValueAt(power, 1, "normal"), 100);
  assert.equal(trackValueAt(power, 0.5, "normal"), 51, "whole percent");
  const speed = laserTrack("speed", 6000);
  assert.equal(trackValueAt(speed, 1, "normal"), 6000, "the bar ends at the machine's max feed");
  assert.equal(trackValueAt(speed, 0.5, "normal") % 10, 1, "a plain drag goes by 10 mm/min from 1");
  assert.equal(trackValueAt(speed, 0.5003, "fine"), 3002, "Ctrl: by the step");
  const rows = familyTrack("row_spacing_mm", {});
  assert.equal(trackValueAt(rows, 0.5, "normal"), 1.05);
  assert.equal(trackText(rows, 0.4), "0.4");
});

test("Up and Down step 1 (Shift 10) on whole numbers, the field's step on decimals", () => {
  const power = laserTrack("power", 6000);
  assert.equal(trackStepped(power, 60, 1, "normal"), 61);
  assert.equal(trackStepped(power, 60, -1, "coarse"), 50);
  assert.equal(trackStepped(power, 60.5, 1, "normal"), 61.5, "an off-grid value stays off the grid");
  assert.equal(trackStepped(power, 100, 1, "normal"), 100, "not past the bar");
  assert.equal(trackStepped(familyTrack("stitch_length_mm", {}), 2.5, 1, "normal"), 2.6);
  const feed = familyTrack("feed_mm_min", {});
  assert.equal(trackStepped(feed, 20_000, 1, "normal"), 20_001, "a typed feed past the bar still steps");
  assert.equal(trackBar(feed, 20_000), 1);
});

test("the machine's Max speed and Z travel end the plotter Speed and the CNC Depth bars", () => {
  assert.equal(familyTrack("speed", { maxSpeed: 600 }).max, 600);
  assert.equal(familyTrack("depth_mm", { maxDepth: 25 }).max, 25);
  assert.equal(familyTrack("depth_mm", { maxDepth: "x" }).max, 10, "a missing limit keeps the range");
  assert.equal(trackBar(familyTrack("pressure", {}), null), 0);
});

test("the fills' numbers have the session's ranges (`0160` 21.3, 21.4)", () => {
  assert.deepEqual([familyTrack("staggers", {}).min, familyTrack("staggers", {}).max], [1, 20]);
  assert.deepEqual([familyTrack("expand_mm", {}).min, familyTrack("expand_mm", {}).max], [-2, 2]);
  assert.equal(familyTrack("underlay_spacing_mm", {}).min, 0.3);
  const body = source("FamilyBody.tsx");
  assert.match(body, /label="End row spacing"/);
  assert.match(body, /label="Underlay"/);
  assert.match(body, /label="Clockwise"/);
});

test("slice 7's fills: Meander's Pattern pick and Re-roll seed, From and To in whole percent (`0160` 21.4 to 21.6)", () => {
  assert.deepEqual([familyTrack("seed", {}).min, familyTrack("seed", {}).max], [0, 9999]);
  assert.deepEqual([familyTrack("scale_pct", {}).min, familyTrack("scale_pct", {}).max], [10, 400]);
  assert.equal(familyTrack("from_pct", {}).decimals, 0);
  const body = source("FamilyBody.tsx");
  assert.match(body, /aria-label="Re-roll seed"/);
  assert.match(body, /onEdit\("seed", "next"\)/);
  assert.match(body, /label="Pattern"/);
});
