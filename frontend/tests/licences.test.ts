// The Licences view's pure parts (`specs/0160-embroidery` criterion 124, `ux-notes.md` 24.2): the
// entries as decoded, and the opener as a toggle of the one side pane.
import assert from "node:assert/strict";
import { test } from "node:test";

import { closeLicences, licencesOpen, readLicences, toggleLicences } from "../src/lib/licences.ts";
import { claimPane, openPane, registerPaneCloser } from "../src/lib/sidePaneStore.ts";

test("criterion 124: entries decode with their files; a broken one is left out", () => {
  const json = JSON.stringify([
    { name: "Curvyo", spdx: "AGPL-3.0-or-later", licenceText: "GNU AFFERO" },
    { name: "pyembroidery", spdx: "MIT", source: "https://github.com/EmbroidePy/pyembroidery", files: ["src/jef_write.rs", 3], notice: "networkx BSD-3-Clause", licenceText: "MIT License" },
    { name: "broken" },
  ]);
  const entries = readLicences(json);
  assert.deepEqual(
    entries.map((e) => e.name),
    ["Curvyo", "pyembroidery"],
  );
  assert.deepEqual(entries[1].files, ["src/jef_write.rs"]);
  assert.equal(entries[1].notice, "networkx BSD-3-Clause", "the notice is shown, BSD-3 included");
  assert.deepEqual(readLicences("not json"), []);
});

test("UX 24.2: the opener toggles the pane, and another pane closes it", () => {
  let fontOpen = false;
  registerPaneCloser("font-preview", () => {
    fontOpen = false;
  });
  toggleLicences();
  assert.equal(licencesOpen(), true);
  assert.equal(openPane(), "licences");
  toggleLicences();
  assert.equal(licencesOpen(), false);
  assert.equal(openPane(), null);
  toggleLicences();
  fontOpen = true;
  claimPane("font-preview");
  assert.equal(licencesOpen(), false, "the font preview replaces it");
  assert.equal(fontOpen, true);
  toggleLicences();
  assert.equal(fontOpen, false, "and it replaces the font preview");
  closeLicences();
});
