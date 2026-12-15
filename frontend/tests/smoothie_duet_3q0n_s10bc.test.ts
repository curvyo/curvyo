// `specs/3q0n-machine-setup-and-jog` slices 10b and 10c: the Settings tab on a Smoothieware config (the
// review is a table of key, old, new) and on a Duet's config.g (a line of detail under an overridden row).
// The rules are Rust's; here the shape the shell decodes and the wiring a source check can see.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { decodeSettingsView } from "../src/lib/machineSettingsView.ts";

const base = { not_read: false, member: false, groups: [], bar: {}, footer: {}, failure: null, lock_line: null, program: null };

test("s10b_c02 a view with a key review decodes and carries the source", () => {
  const view = decodeSettingsView(
    JSON.stringify({
      ...base,
      source: "smoothie_config",
      restart_line: "Takes effect after a reset",
      review: {
        name: "config",
        diff: "",
        keys: [{ key: "smoothie:acceleration", from: "3000", to: "2500" }],
        backup: "Backup first: the whole config, read back, kept on the connector host",
        count: 1,
        confirm: { enabled: true, cause: null, busy: false },
      },
    }),
  );
  assert.equal(view?.source, "smoothie_config");
  assert.equal(view?.review?.keys?.[0]?.to, "2500");
  assert.equal(view?.restart_line, "Takes effect after a reset");
});

test("s10c_c02 a row carries its secondary text and a detail line", () => {
  const row = { key: "duet:M92.X", name: "X steps per mm", code: "M92 X", detail: "config-override.g sets this again (100.000). A change in config.g may not be the one that runs." };
  const view = decodeSettingsView(JSON.stringify({ ...base, source: "duet_config_g", groups: [{ name: "Motors and steps", rows: [row], changed: 0, locked: 0 }] }));
  assert.equal(view?.groups[0]?.rows[0]?.code, "M92 X");
  assert.ok(view?.groups[0]?.rows[0]?.detail?.startsWith("config-override.g sets this again"));
});

test("s10b_c02 the tab draws the key table, the row draws its code and detail, nothing pops open", () => {
  const tab = readFileSync(new URL("../src/components/machinePane/SettingsTab.tsx", import.meta.url), "utf8");
  assert.ok(tab.includes("view.review.keys"), "a per-key source shows the key table");
  assert.ok(!/<Dialog|AlertDialog|toast\(/.test(tab), "no dialog and no notice");
  const rows = readFileSync(new URL("../src/components/machinePane/SettingRows.tsx", import.meta.url), "utf8");
  assert.ok(rows.includes("row.code ?? row.key"), "the secondary text is the key as the file writes it");
  assert.ok(rows.includes("row.detail"), "the detail line stands under its row");
  const io = readFileSync(new URL("../src/hooks/useMachineSettingsIo.ts", import.meta.url), "utf8");
  assert.ok(io.includes("notes: answer.notes"), "the notes of the read reach the session");
});
