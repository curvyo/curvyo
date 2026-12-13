import assert from "node:assert/strict";
import test from "node:test";

import { parseViewOnly, viewOnlyLine, viewOnlySaveTooltip } from "../src/lib/viewOnly.ts";
import { projectStatus, projectTitle } from "../src/lib/projectText.ts";

test("an empty text is not view only; a notice names the feature and the release", () => {
  assert.equal(parseViewOnly(""), null);
  assert.deepEqual(parseViewOnly('{"feature":"cnc.pocket_clearing","since":"1.6"}'), {
    feature: "cnc.pocket_clearing",
    since: "1.6",
  });
  assert.deepEqual(parseViewOnly('{"feature":"a.b","since":null}'), { feature: "a.b", since: null });
});

test("the notice line says editing and saving are off, with and without the release", () => {
  assert.equal(
    viewOnlyLine({ feature: "a.b", since: "1.5" }, false),
    "Made with a newer Curvyo (uses a.b, new in Curvyo 1.5). Editing and saving are off so nothing is lost.",
  );
  assert.equal(
    viewOnlyLine({ feature: "a.b", since: null }, false),
    "Made with a newer Curvyo (uses a.b). Editing and saving are off so nothing is lost.",
  );
  assert.equal(
    viewOnlyLine({ feature: "a.b", since: "1.5" }, true),
    "Shared from a newer Curvyo (uses a.b, new in Curvyo 1.5). Editing is off so nothing is lost.",
  );
});

test("the disabled Save keeps its tooltip and adds the reason", () => {
  assert.equal(viewOnlySaveTooltip("Save (Ctrl+S)"), "Save (Ctrl+S)\nMade with a newer Curvyo. Saving is off.");
});

test("the status line and the title say view only", () => {
  assert.equal(projectStatus("Poster.curvyo", false, false, "", true), "View only");
  assert.equal(projectStatus("Poster.curvyo", false, true, "", true), "File missing");
  assert.equal(projectTitle("Poster.curvyo", false, true), "Poster.curvyo (view only) — Curvyo");
  assert.equal(projectTitle(null, false, true), "Curvyo (view only)");
});
